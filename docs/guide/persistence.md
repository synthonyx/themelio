# Persistence: running on a durable backend

Every chapter so far that touched storage held a `MemoryBackend` — a `BTreeMap`
behind a mutex, perfect for a test or a cache-tier module, gone the moment the
process exits. A real service needs its data to survive a restart. This chapter
moves a module onto a durable backend, `PostgresBackend`, and the headline is how
*little* changes: it implements the same `Backend`, `ErasableBackend`, and
`RetentionBackend` traits as the in-memory backend, so the module that holds it
does not know — or care — which one it got.

`PostgresBackend` lives behind `themelio-storages`' `postgres` feature — the
durable sibling of the default `memory` backend (runtime tier). It is the first
Themelio code with a hard `tokio` + `sqlx` dependency, and the reasoning for why
that is sanctioned *and confined* is [ADR 0015](../adr/0015-postgres-backend.md). The short version:
the runtime tier is exactly where async and heavy I/O dependencies are allowed to
live, the heavy deps stay behind the `postgres` feature (a default build pulls
neither), the byte-CRUDP `Backend` trait itself stays executor-agnostic, and `sqlx`
types are walled inside this one crate — they never appear in a signature your
module sees.

## Swapping the backend

A module holds *some* `Backend`; it does not name a concrete one. So switching
from in-memory to Postgres is a wiring change at the composition root, not a
change to the module. Where the in-memory build wrote

```rust
let store = MemoryBackend::with_clock(clock);
```

the durable build hands the backend a connection pool and a clock instead:

```rust
use themelio_storages::postgres::PostgresBackend;

let pool = /* sqlx PgPool, built by your service */;
let store = PostgresBackend::new(pool, clock);
store.ensure_schema().await?;
```

`store` now satisfies the same `Backend` bound the module already required, so
the module — its `create`/`read`/`update`/`delete`/`paginate` calls, the
[Composing a service](composing-a-service.md) wiring around it — is untouched.
That symmetry is the point of keeping the trait byte-opaque and the concrete
backend a wiring detail: you prove a module against `MemoryBackend` in a unit
test that needs no database, and run it against Postgres in production.

## The pool and the clock are yours to provide

`PostgresBackend::new` takes two things, and both are deliberately the caller's:

- **A `PgPool`.** The backend does not open connections, parse a connection
  string, or own the pool's lifecycle — your service builds the pool (and decides
  its size, timeouts, and TLS; see below) and lends it in. One pool can back
  several `PostgresBackend`s.
- **A `Clock`.** `PostgresBackend<C: Clock>` mirrors `MemoryBackend<C>`
  ([ADR 0010](../adr/0010-retention-by-age.md)): every `create`/`update` stamps a
  write-time from the injected clock so retention can later sweep by age. This is
  the same `Clock` port as everywhere else ([ADR 0002](../adr/0002-trusted-time-in-spine.md)) —
  inject your `SystemClock` in production, a `MockClock` in a test that drives
  retention deterministically.

`ensure_schema()` creates the backend's single key-value table if it is not
already there (`CREATE TABLE IF NOT EXISTS`), so it is safe to call on every boot.
It covers *this backend's* table only; any schema your product owns beyond that is
your migration story, not Themelio's.

## The same compliance capabilities, now durable

Because `PostgresBackend` implements the full set of storage traits from
[The compliance vocabulary](compliance-vocabulary.md), the GDPR behaviour you
wired against the in-memory backend carries over unchanged:

- **`ErasableBackend`** — `soft_delete` tombstones a key (the value leaves the
  active view, a `Tombstone` keeps the `Origin` that ordered it for Art. 5(1)(e)/30),
  `purge` is the Art. 17 hard-erase that leaves no trace, and `tombstone(key)`
  reads the record back. Live vs tombstoned is a column on the row, mirroring the
  in-memory `Entry` model.
- **`RetentionBackend`** — `apply_retention(now, policy)` sweeps every row older
  than `policy.max_age` to a `System`-attributed tombstone and returns the count,
  exactly as the in-memory sweep does. The natural home is still the runtime's
  `on_idle` hook; read the time with `cx.now()` and call it on each retained
  backend.

So Art. 5(1)(e) storage limitation — the retention sweep the compliance-vocabulary
chapter taught against `MemoryBackend` — now runs against a database that survives
a restart, with no change to how you call it.

## Backend-native erasure by subject

The compliance-vocabulary chapter's Art. 17 story is a product-side fan-out:
resolve a `DataSubjectId` to the set of keys that hold that subject's data
through your own index, then `purge(&keys)`. That still works against
`PostgresBackend`, and it is still the model for `MemoryBackend` — the base
`Backend`/`ErasableBackend` traits are unchanged. But a SQL database can do
better than a key-by-key fan-out, and `PostgresBackend` exposes two inherent
methods that let it:

```rust
backend.create_for_subject(b"profile:42", value, &subject).await?;
// …later, when the subject exercises Art. 17:
let removed: usize = backend.erase_subject(&subject).await?;
```

`create_for_subject` is `create` that also tags the row with a `DataSubjectId`;
plain `create` leaves the tag NULL, so opting in is per-write. `erase_subject`
is then a single indexed `DELETE … WHERE subject_id = $1` — one hard delete that
removes every row carrying that subject, returning how many it removed, and
idempotent (a second call returns 0). It is the durable-backend *optimization*
of the same purge fan-out, not a new compliance contract: instead of the product
looking up N keys and issuing N purges, the database deletes the subject's rows
in one statement.

What this does *not* move is ownership of the index. The product still owns the
`DataSubjectId → keys` mapping that decides which writes belong to a subject and
what `create_for_subject` tags them with; Postgres simply maintains the
`subject_id` column and does the indexed delete natively. These are inherent
methods on `PostgresBackend` rather than a trait, deliberately: there is one
consumer today (this backend), so per the rule of three the capability stays
where it is used rather than being promoted into `Backend`. If a second durable
backend needs the same shape, that is when it becomes a trait. See
[ADR 0016](../adr/0016-backend-subject-erasure-encryption.md).

## Encryption at rest

GDPR Art. 32 wants sensitive personal data encrypted at rest. `PostgresBackend`
offers this as an opt-in builder step:

```rust
use themelio_foundation::Secret;

let store = PostgresBackend::new(pool, clock)
    .with_encryption(Secret::new(key /* [u8; 32] */));
```

Two things are worth understanding here. The first is *encrypt-all-when-keyed*:
when a key is present, **every** value column is encrypted at rest, not just the
ones you think of as sensitive. That is a deliberate consequence of the
byte-opaque contract. The `Pii<_, Sensitive>` marker that classifies sensitivity
in your types is lost the moment a value crosses into the backend as bytes — the
backend sees a `Vec<u8>` and nothing about how it was tagged. Rather than have
the backend carry a parallel sensitivity column (re-introducing exactly the
metadata coupling the byte-opaque trait exists to avoid), the mechanism-neutral
choice is to encrypt everything. That is a superset of the requirement —
sensitive data is covered because all data is — and it keeps sensitivity
classification a type-level concern in your product, where it belongs. Keys stay
plaintext, so lookup, pagination, and `erase_subject` keep working.

The second is that the round-trip is *transparent*: encryption happens on write
and decryption on read inside the backend, using AEAD (XChaCha20Poly1305, with a
random nonce per write). Your module's `create`/`read`/`paginate` calls are
unchanged whether or not a key is set; a value written under encryption that is
later read back with the wrong key (or a corrupt blob) surfaces as
`PostgresError::Crypto` rather than silent garbage.

The key is yours to manage. `with_encryption` takes the spine's
`Secret<[u8; 32]>` — you inject it the same way you inject the pool and the
clock, and where it comes from (an env var, a secrets manager, a hardware module)
is your deployment's call. A `KeyProvider`/KMS port and key rotation are a clean
future addition but are not in this increment; today the kit takes one injected
key. The rationale — why encrypt-all, why XChaCha20Poly1305, why a random nonce,
why an injected key rather than a port — is [ADR 0016](../adr/0016-backend-subject-erasure-encryption.md).

Note that this is encryption *at rest*, of the values the backend stores. It is
independent of, and not a substitute for, encryption *in transit* between your
service and the database — which is the next section's subject, and which the kit
deliberately leaves to you.

## TLS is your application's choice, not the kit's

One deliberate omission to be aware of when you build the pool: the
`themelio-storages` `postgres` feature declares `sqlx` with a **minimal** feature
set — `runtime-tokio` and `postgres`, and **no TLS feature**. That is not an
oversight. A TLS feature pulls a cryptography backend (`ring`, whose license is
not on Themelio's `deny.toml` allow-list), and Themelio will not impose that on
every consumer of the kit. TLS to your database is a real and often necessary
choice — but it is *your* choice, made in *your* `Cargo.toml`. Because Cargo
unions features across the dependency graph, enabling `sqlx`'s TLS feature in your
own crate turns it on for the pool you build and hand in, without the kit ever
depending on it. The kit stays `cargo deny`-clean for everyone; you opt into the
TLS posture your deployment needs.

(The `postgres` feature also uses `sqlx`'s runtime query API rather than the
compile-time `query!` macros, so it builds with no database reachable and no
offline `.sqlx` cache — relevant when you build the kit, not when you call it.)

## Through the facade

Enable the `storage-postgres` feature on the facade, or depend on
`themelio-storages` (with its `postgres` feature) directly for a tighter tree:

```toml
[dependencies]
themelio = { version = "0.1", features = ["storage-postgres"] }
```

The full decision record for the backend and its no-TLS rationale is
[ADR 0015](../adr/0015-postgres-backend.md); subject erasure and encryption at
rest are [ADR 0016](../adr/0016-backend-subject-erasure-encryption.md).
