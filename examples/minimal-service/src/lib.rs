//! A minimal ledger RTM, built against the M3 hosted runtime.
//!
//! Demonstrates the whole seam end to end: a [`Ledger`] module declares a
//! [`LedgerConfig`] (trusted clock + BLAKE3 audit sink + a `BaseOrigin`
//! principal), holds an in-memory [`Backend`], and serves two operations —
//! [`Transfer`] and [`GetBalance`] — through `DispatchAsync`. A transfer reads
//! balances from the backend with safe math, persists the result, and records
//! an attributed entry on the audit chain via the wired `Context`.
//!
//! Everything regulation-shaped (the audit attribution, the trusted-time
//! reading) flows through spine primitives; this crate is a plain consumer.

use std::fmt;

use themelio::audit::{Blake3, FileAuditLogger};
use themelio::clock::SystemClock;
use themelio::foundation::audit::{AuditEntry, AuditRecord};
use themelio::foundation::config::Config;
use themelio::foundation::error::DispatchError;
use themelio::foundation::event::Event;
use themelio::foundation::origin::{BaseOrigin, OriginSnapshot, OriginTrait, PrincipalId};
use themelio::runtime::{Context, DispatchAsync, Hooks, Module};
use themelio::storage::Backend;
use themelio::storage_memory::{MemoryBackend, MemoryError};

/// A domain event: funds moved between two accounts.
#[derive(Debug)]
pub struct Transferred {
    /// The debited account.
    pub from: String,
    /// The credited account.
    pub to: String,
    /// The amount moved.
    pub amount: u64,
}

impl Event for Transferred {}

/// The runtime-wide event aggregate for this module.
#[derive(Debug)]
pub enum LedgerEvent {
    /// A [`Transferred`] event.
    Transferred(Transferred),
}

impl From<Transferred> for LedgerEvent {
    fn from(event: Transferred) -> Self {
        LedgerEvent::Transferred(event)
    }
}

/// Ledger failures.
#[derive(Debug)]
pub enum LedgerError {
    /// The debited account lacked the funds.
    InsufficientFunds {
        /// The account that was short.
        account: String,
    },
    /// The credited balance would overflow `u64`.
    BalanceOverflow,
    /// The storage backend failed.
    Storage(MemoryError),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LedgerError::InsufficientFunds { account } => {
                write!(f, "account `{account}` has insufficient funds")
            }
            LedgerError::BalanceOverflow => f.write_str("credited balance would overflow"),
            LedgerError::Storage(error) => write!(f, "storage: {error}"),
        }
    }
}

impl std::error::Error for LedgerError {}

impl From<MemoryError> for LedgerError {
    fn from(error: MemoryError) -> Self {
        LedgerError::Storage(error)
    }
}

impl From<LedgerError> for DispatchError {
    fn from(error: LedgerError) -> Self {
        DispatchError::module(LedgerConfig::MODULE, error)
    }
}

/// The module's compliance / DI configuration.
pub struct LedgerConfig;

impl Config for LedgerConfig {
    const MODULE: &'static str = "ledger";
    type RuntimeEvent = LedgerEvent;
    type Event = Transferred;
    type Error = LedgerError;
    type Origin = BaseOrigin<PrincipalId>;
    type Clock = SystemClock;
    type Audit = FileAuditLogger;
}

/// The ledger module — holds its own storage backend.
pub struct Ledger {
    backend: MemoryBackend,
}

impl Ledger {
    /// Build a ledger over the given backend.
    #[must_use]
    pub fn new(backend: MemoryBackend) -> Self {
        Self { backend }
    }

    /// The balance of `account` (absent accounts read as zero).
    async fn balance(&self, account: &str) -> Result<u64, LedgerError> {
        match self.backend.read(account.as_bytes()).await? {
            Some(bytes) => Ok(decode_u64(&bytes)),
            None => Ok(0),
        }
    }

    /// Set `account`'s balance, creating the entry if it does not exist yet.
    async fn set_balance(&self, account: &str, balance: u64) -> Result<(), LedgerError> {
        let value = balance.to_le_bytes().to_vec();
        match self.backend.update(account.as_bytes(), value.clone()).await {
            Ok(()) => Ok(()),
            Err(MemoryError::NotFound) => {
                self.backend.create(account.as_bytes(), value).await?;
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}

impl Module for Ledger {
    type Config = LedgerConfig;
}

impl Hooks for Ledger {}

/// Move `amount` from one account to another.
pub struct Transfer {
    /// The debited account.
    pub from: String,
    /// The credited account.
    pub to: String,
    /// The amount to move.
    pub amount: u64,
}

impl DispatchAsync<Transfer> for Ledger {
    type Output = AuditEntry<Blake3>;

    async fn dispatch(
        &self,
        cx: &Context<LedgerConfig>,
        origin: &BaseOrigin<PrincipalId>,
        op: Transfer,
    ) -> Result<AuditEntry<Blake3>, DispatchError> {
        let from_balance = self.balance(&op.from).await?;
        let to_balance = self.balance(&op.to).await?;

        // Safe math: a short balance or an overflow is a typed error, never a
        // panic or a wrap.
        let from_after =
            from_balance
                .checked_sub(op.amount)
                .ok_or(LedgerError::InsufficientFunds {
                    account: op.from.clone(),
                })?;
        let to_after = to_balance
            .checked_add(op.amount)
            .ok_or(LedgerError::BalanceOverflow)?;

        self.set_balance(&op.from, from_after).await?;
        self.set_balance(&op.to, to_after).await?;

        // The module attributes the entry itself — it knows its concrete origin
        // type, so no generic origin→snapshot is needed (ADR 0005).
        let who = match origin.principal() {
            Some(principal) => OriginSnapshot::Principal(principal.clone()),
            None => OriginSnapshot::System,
        };
        let record = AuditRecord::new(cx.now(), who, origin.correlation_id(), "ledger.transfer");
        let entry = cx.record(record)?;
        Ok(entry)
    }
}

/// Read an account's balance.
pub struct GetBalance {
    /// The account to query.
    pub account: String,
}

impl DispatchAsync<GetBalance> for Ledger {
    type Output = u64;

    async fn dispatch(
        &self,
        _cx: &Context<LedgerConfig>,
        _origin: &BaseOrigin<PrincipalId>,
        op: GetBalance,
    ) -> Result<u64, DispatchError> {
        self.balance(&op.account).await.map_err(Into::into)
    }
}

/// Decode a little-endian `u64` balance, tolerant of a short or empty slice.
fn decode_u64(bytes: &[u8]) -> u64 {
    let mut buffer = [0u8; 8];
    let take = bytes.len().min(8);
    buffer[..take].copy_from_slice(&bytes[..take]);
    u64::from_le_bytes(buffer)
}
