# The audit chain

An audit log you can edit after the fact is not evidence. Themelio's audit
chain is tamper-evident by construction: each entry hashes the previous one, so
altering, reordering, or dropping any entry breaks the chain in a way that
verification detects. You do not check a policy that says "the log must not be
edited" — you check the chain, and the maths refuses to lie.

This chapter assumes you have read [Trusted time](trusted-time.md): every entry
embeds a `TrustedInstant`, so every entry carries its own trust level.

## What an entry records

The content of one audited action is an `AuditRecord` — four fields answering
*when*, *who*, *which request*, and *what*:

```rust
pub struct AuditRecord {
    pub time: TrustedInstant,          // when — carries its own Traceability
    pub origin: OriginSnapshot,        // who — frozen attribution
    pub correlation_id: CorrelationId, // which logical request (NIL = none)
    pub action: String,                // what — an opaque, product-defined label
}
```

`OriginSnapshot` is the frozen attribution an entry carries — `System` for an
action with no external principal, or `Principal(PrincipalId)` for one
attributed to someone. The `PrincipalId` is opaque text: whether it is a user
id, a service name, or a key fingerprint is your product's policy, never the
spine's. `CorrelationId` is a 16-byte id (the W3C trace-id width, so an HTTP
adapter can map it without loss) tying together everything done while handling
one logical request; `CorrelationId::NIL` means "no correlation". `action` is an
opaque label — the spine never parses it. If you need structured action data,
that is your product's concern.

```rust
use themelio_foundation::audit::AuditRecord;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::correlation::CorrelationId;

let record = AuditRecord::new(
    clock.now(),
    OriginSnapshot::Principal(PrincipalId::new("user:1138")),
    CorrelationId::NIL,
    "account.closed",
);
```

## The chain is generic over its hasher

An entry placed in the chain is an `AuditEntry<H>`, where `H` is the hash
algorithm:

```rust
pub struct AuditEntry<H: Hasher> {
    pub sequence: u64,        // 0-based position
    pub record: AuditRecord,
    pub prev_hash: H::Output, // link to the previous entry
}
```

The hasher is a type parameter, not a hardcoded primitive, because the chain
*logic* must be identical whether it runs under BLAKE3 (the hosted default) or
SHA-256 (the EOS kernel's choice). Making it a parameter means **one chain is
one hasher by construction**: a chain that mixed hashers would not even
type-check. A consumer supplies a hasher by implementing the one-method `Hasher`
port; the hosted default is `Blake3` from `themelio-runtime`'s `audit` module.

The fields are public on purpose. Tamper is something done to *bytes* — on disk,
over a wire — that no constructor can prevent, so the security property is not
"a bad chain is unconstructable" but "a bad chain fails verification". Public
fields are what let a persistence layer reconstruct entries when decoding a
stored chain, and what let test suites build deliberately-broken chains to prove
detection works.

## Building and verifying a chain

You grow a chain with two constructors, never by setting `sequence`/`prev_hash`
by hand:

```rust
use themelio_runtime::audit::Blake3;
use themelio_foundation::audit::{AuditEntry, verify_chain};

let genesis = AuditEntry::<Blake3>::genesis(first_record);   // sequence 0, zero prev_hash
let second  = AuditEntry::link(&genesis, second_record)?;    // sequence 1, prev_hash = genesis hash

verify_chain::<Blake3>(&[genesis, second])?;
```

`genesis` builds entry 0 with `prev_hash` set to the hasher's zero value.
`link` appends after a previous entry: it sets `sequence` to `prev + 1` using
checked arithmetic (a chain longer than `u64::MAX` is an *error*, not a wrap) and
`prev_hash` to the previous entry's hash. The hash that links entries is computed
over a deterministic canonical encoding of the entry's fields, so the same entry
hashes identically on any platform and under any consumer (the byte layout is
pinned by [ADR 0004](../adr/0004-audit-entry-shape-and-encoding.md)).

`verify_chain` checks the whole chain end to end and returns a typed
`ChainError` — it never panics. It verifies that:

- the first entry is a genesis (sequence 0, zero `prev_hash`) — else `MissingGenesis`;
- sequence numbers are contiguous from 0 — else `NonContiguousSequence`;
- every `prev_hash` matches the prior entry's hash — else `BrokenLink` (the
  signature of a tampered or reordered entry);
- monotonic readings never go backwards — else `MonotonicRegression`, an
  intra-chain clock anomaly.

An empty slice is a valid (empty) chain. Because every entry embeds a
`TrustedInstant`, a compliance check layers cleanly on top of a verified chain —
for example, "every MiFID-reportable entry carries `Synced` within 100µs" is
just a fold over `entry.record.time.traceable_within(...)`.

## Durable chains with `FileAuditLogger`

In a hosted service you do not hand-build chains; you append records to an
`AuditLogger` and let it handle linkage and durability. The spine defines the
port; `themelio-runtime`'s `audit` module supplies the file-backed implementation:

```rust
use themelio_runtime::audit::FileAuditLogger;
use themelio_foundation::audit::AuditLogger;

let mut logger = FileAuditLogger::open("audit.log")?;
let entry = logger.append(record)?;   // links, encodes, flushes + fsyncs, returns the entry
```

`append` links the record onto the existing chain, writes its canonical encoding
to the file, and `flush`es plus `sync_data`s before returning — the entry is on
the physical device before `append` reports success, which is what the
DORA/ISO durability rows require. The file format is, per entry, an 8-byte
length prefix followed by that entry's canonical bytes.

The interesting half is `open`. It reads any existing file, decodes it back into
entries, and runs `verify_chain` *before* handing you the logger. A file that
was truncated, corrupted, or tampered with fails to open — you cannot silently
extend a broken chain. This is how durability survives a restart and stays
honest across one: the integrity guarantee is re-established every time the log
is reopened, not just while the process that wrote it is alive.

The decisions behind the chain are recorded in
[ADR 0003](../adr/0003-hasher-parametric-audit-chain.md) (why the chain is
parametric over a hasher port) and
[ADR 0004](../adr/0004-audit-entry-shape-and-encoding.md) (the exact entry shape
and the canonical byte encoding that becomes a compatibility surface the moment a
chain hits disk).
