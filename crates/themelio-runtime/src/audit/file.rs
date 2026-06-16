//! A file-backed, chain-verifying audit sink.
//!
//! On `open`, any existing file is decoded back into entries and run through
//! the spine's `verify_chain`; on `append`, each entry is linked, encoded with
//! the spine's canonical encoding (ADR 0004), and flushed+synced to disk. The
//! file format is, per entry, an 8-byte little-endian length prefix followed by
//! that entry's `canonical_bytes()`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditLogger, AuditRecord, ChainError, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

use crate::audit::hasher::Blake3;

const NANOS_PER_SEC: u128 = 1_000_000_000;

/// Failure opening, decoding, or appending to a [`FileAuditLogger`].
#[derive(Debug)]
#[non_exhaustive]
pub enum FileAuditError {
    /// An underlying filesystem error.
    Io(io::Error),
    /// The stored chain is truncated or its encoding is malformed.
    Corrupt(&'static str),
    /// The stored chain failed integrity verification.
    Chain(ChainError),
}

impl fmt::Display for FileAuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileAuditError::Io(error) => write!(f, "audit file I/O error: {error}"),
            FileAuditError::Corrupt(what) => write!(f, "corrupt audit file: {what}"),
            FileAuditError::Chain(error) => write!(f, "audit chain verification failed: {error}"),
        }
    }
}

impl std::error::Error for FileAuditError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            FileAuditError::Io(error) => Some(error),
            FileAuditError::Chain(error) => Some(error),
            FileAuditError::Corrupt(_) => None,
        }
    }
}

impl From<io::Error> for FileAuditError {
    fn from(error: io::Error) -> Self {
        FileAuditError::Io(error)
    }
}

const fn corrupt(what: &'static str) -> FileAuditError {
    FileAuditError::Corrupt(what)
}

/// A file-backed audit sink: appends BLAKE3-chained entries and re-verifies the
/// whole chain when reopened, so durability survives process restarts.
#[derive(Debug)]
pub struct FileAuditLogger {
    writer: BufWriter<File>,
    last: Option<AuditEntry<Blake3>>,
}

impl FileAuditLogger {
    /// Open the audit file at `path`, creating it if absent. Any existing chain
    /// is decoded and verified before the logger is returned, so a tampered or
    /// truncated file is rejected at open time rather than silently extended.
    ///
    /// # Errors
    /// [`FileAuditError::Io`] on a filesystem error, [`FileAuditError::Corrupt`]
    /// if the stored bytes do not decode, or [`FileAuditError::Chain`] if the
    /// decoded chain fails verification.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, FileAuditError> {
        let path = path.as_ref();
        let entries = match File::open(path) {
            Ok(mut file) => {
                let mut buffer = Vec::new();
                file.read_to_end(&mut buffer)?;
                decode_chain(&buffer)?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        verify_chain(&entries).map_err(FileAuditError::Chain)?;
        let last = entries.into_iter().next_back();
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            writer: BufWriter::new(file),
            last,
        })
    }

    /// The most recently appended entry, or `None` if the chain is empty.
    #[must_use]
    pub fn last(&self) -> Option<&AuditEntry<Blake3>> {
        self.last.as_ref()
    }
}

impl AuditLogger for FileAuditLogger {
    type Hasher = Blake3;
    type Error = FileAuditError;

    fn append(&mut self, record: AuditRecord) -> Result<AuditEntry<Blake3>, FileAuditError> {
        let entry = match &self.last {
            None => AuditEntry::<Blake3>::genesis(record),
            Some(previous) => AuditEntry::link(previous, record).map_err(FileAuditError::Chain)?,
        };
        let bytes = entry.canonical_bytes();
        let len =
            u64::try_from(bytes.len()).map_err(|_| FileAuditError::Corrupt("entry too large"))?;
        self.writer.write_all(&len.to_le_bytes())?;
        self.writer.write_all(&bytes)?;
        self.writer.flush()?;
        // Durability: the DORA/ISO retention rows require the entry to survive a
        // restart, so force it to the device before reporting success.
        self.writer.get_ref().sync_data()?;
        self.last = Some(entry.clone());
        Ok(entry)
    }
}

// --- decoding: the inverse of themelio_foundation::audit canonical encoding ---

/// A bounds-checked forward cursor over a byte slice. Every advance is checked,
/// so a truncated file yields `None` rather than a panic.
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn take_u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    /// A `len`-prefixed byte run (the encoder's `len ‖ bytes` framing).
    fn take_framed(&mut self) -> Option<&'a [u8]> {
        let len = self.take_u64()?;
        self.take(usize::try_from(len).ok()?)
    }
}

fn decode_chain(bytes: &[u8]) -> Result<Vec<AuditEntry<Blake3>>, FileAuditError> {
    let mut reader = Reader::new(bytes);
    let mut entries = Vec::new();
    while reader.remaining() > 0 {
        let blob = reader
            .take_framed()
            .ok_or(corrupt("truncated entry frame"))?;
        entries.push(decode_entry(blob)?);
    }
    Ok(entries)
}

fn decode_entry(blob: &[u8]) -> Result<AuditEntry<Blake3>, FileAuditError> {
    let mut reader = Reader::new(blob);
    let mut fields: BTreeMap<&[u8], &[u8]> = BTreeMap::new();
    while reader.remaining() > 0 {
        let key = reader.take_framed().ok_or(corrupt("truncated field key"))?;
        let value = reader
            .take_framed()
            .ok_or(corrupt("truncated field value"))?;
        fields.insert(key, value);
    }

    let field = |key: &[u8]| fields.get(key).copied().ok_or(corrupt("missing field"));

    let sequence = u64::from_le_bytes(
        field(b"sequence")?
            .try_into()
            .map_err(|_| corrupt("sequence width"))?,
    );
    let wall_nanos = i128::from_le_bytes(
        field(b"wall_clock")?
            .try_into()
            .map_err(|_| corrupt("wall_clock width"))?,
    );
    let monotonic = u64::from_le_bytes(
        field(b"monotonic")?
            .try_into()
            .map_err(|_| corrupt("monotonic width"))?,
    );
    let traceability = decode_traceability(field(b"traceability")?)?;
    let origin = decode_origin(field(b"origin")?)?;
    let correlation_bytes: [u8; 16] = field(b"correlation_id")?
        .try_into()
        .map_err(|_| corrupt("correlation_id width"))?;
    let action = core::str::from_utf8(field(b"action")?)
        .map_err(|_| corrupt("action utf8"))?
        .to_owned();
    let prev_hash: [u8; 32] = field(b"prev_hash")?
        .try_into()
        .map_err(|_| corrupt("prev_hash width"))?;

    Ok(AuditEntry {
        sequence,
        record: AuditRecord::new(
            TrustedInstant::new(
                WallClock::from_nanos(wall_nanos),
                MonotonicNanos::from_nanos(monotonic),
                traceability,
            ),
            origin,
            CorrelationId::from_bytes(correlation_bytes),
            action,
        ),
        prev_hash,
    })
}

fn decode_traceability(value: &[u8]) -> Result<Traceability, FileAuditError> {
    let mut reader = Reader::new(value);
    let tag = reader.take(1).ok_or(corrupt("traceability tag"))?[0];
    match tag {
        0 => Ok(Traceability::Unverified),
        1 => {
            let source = decode_source(reader.take(1).ok_or(corrupt("sync source tag"))?[0])?;
            let nanos = u128::from_le_bytes(
                reader
                    .take(16)
                    .ok_or(corrupt("divergence width"))?
                    .try_into()
                    .map_err(|_| corrupt("divergence width"))?,
            );
            Ok(Traceability::Synced {
                source,
                max_divergence: duration_from_nanos(nanos)?,
            })
        }
        _ => Err(corrupt("traceability tag")),
    }
}

fn decode_source(tag: u8) -> Result<SyncSource, FileAuditError> {
    match tag {
        0 => Ok(SyncSource::Ntp),
        1 => Ok(SyncSource::Ptp),
        2 => Ok(SyncSource::Gnss),
        3 => Ok(SyncSource::Hardware),
        4 => Ok(SyncSource::Authority),
        _ => Err(corrupt("sync source tag")),
    }
}

fn decode_origin(value: &[u8]) -> Result<OriginSnapshot, FileAuditError> {
    let (tag, rest) = value.split_first().ok_or(corrupt("origin tag"))?;
    match tag {
        0 => Ok(OriginSnapshot::System),
        1 => {
            let principal = core::str::from_utf8(rest).map_err(|_| corrupt("principal utf8"))?;
            Ok(OriginSnapshot::Principal(PrincipalId::new(principal)))
        }
        _ => Err(corrupt("origin tag")),
    }
}

/// Reconstruct a [`Duration`] from total nanoseconds (`u128`), the form the
/// encoder stores. Uses checked div/rem (constant divisor, never `None`) and
/// guards the seconds range, so an out-of-range value errors rather than wraps.
fn duration_from_nanos(total: u128) -> Result<Duration, FileAuditError> {
    let secs = total
        .checked_div(NANOS_PER_SEC)
        .ok_or(corrupt("divergence seconds"))?;
    let subsec = total
        .checked_rem(NANOS_PER_SEC)
        .ok_or(corrupt("divergence subsec"))?;
    let secs = u64::try_from(secs).map_err(|_| corrupt("divergence too large"))?;
    let subsec = u32::try_from(subsec).map_err(|_| corrupt("divergence subsec"))?;
    Ok(Duration::new(secs, subsec))
}
