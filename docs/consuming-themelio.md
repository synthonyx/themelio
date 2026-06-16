# Consuming Themelio — per-project implementation notes

This file is written for the **consuming projects**, not for work on Themelio
itself. Point each product repo's own `CLAUDE.md` at the relevant section here
so an agent working in that repo knows which tier to depend on, how to wire the
spine ports, and what to watch for. For work *on* the library, `CLAUDE.md` and
`docs/architecture.md` in this repo are the authority; this document never
overrides them.

The four consumers we plan for are **Synthonyx EOS**, **Synthonyx Linux**,
**Compass**, and **Synthonyx Sovereign**. New consumers follow the same
procedure described under "The shared model".

---

## The shared model (read first, every project)

Themelio is two tiers across five crates ([ADR 0025](adr/0025-consolidate-to-five-crates.md)).
The **spine** (`themelio-foundation`) is `#![no_std]` + `alloc`, synchronous,
dependency-free, `forbid(unsafe_code)`, dual-licensed Apache-2.0 OR MIT — the
shared compliance *vocabulary*; its regulatory taxonomy and numeric primitives
are default-off feature modules (`themelio_foundation::compliance` /
`::primitives`). The **hosted runtime** (`themelio-runtime` with its
feature-gated `audit`/`clock`/`password`/`mfa`/`auth`/`tracing` modules,
`themelio-storages` with its `memory`/`postgres` backends, `themelio-apis` with
its `axum` adapter, and the `themelio` facade) is `std`, async, heavy deps —
where I/O lives. Heavy deps are opt-in features.

Four rules govern every consumer:

**1. Depend on the narrowest tier you can.** If you do not need I/O, async, or a
network edge, depend on the spine crates directly with `default-features =
false` and stay `no_std`. If you are a service, take the facade and enable only
the features you use. The dependency you *cannot* take dictates the tier: the
moment you need `tokio`/`axum`/`sqlx` you are a runtime consumer, and that is
fine — but do not pull the runtime tier into something that could have stayed on
the spine.

| Project | Consumes | Typically `no_std`? | Product license |
|---|---|---|---|
| EOS | spine only (`-foundation`, `-compliance`) | yes | GPL-3.0 |
| Synthonyx Linux tooling | spine for lean tools; facade for service-like tools | per-tool | (product choice) |
| Compass | facade + selected runtime crates | no | AGPL-3.0 + CLA |
| Sovereign (Rust backend) | facade + full runtime tier | no | AGPL-3.0 + CLA |

The permissive spine license is what makes this table legal: a GPL-3.0 or
AGPL-3.0 product may consume Apache/MIT without friction. The dependency arrow
always points *consumer → Themelio*; never add a copyleft dependency to the
spine to suit a product.

**2. You profile over the spine; you do not fork it or grow it.** The spine
gives mechanism-neutral primitives — `TrustedInstant`, the `Hasher`-parametric
audit chain, `Secret<T: Zeroize>`, `Pii<T, C: PiiCategory>`, `DataSubjectId`,
classification and incident types, `Erasable`. Your regulation-specific *policy*
— the MiFID RTS 25 divergence threshold, the GDPR Art. 17 erasure deadline, the
DORA incident-classification window — lives in **your** repo as a predicate over
the evidence the spine recorded. A type named `MifidClock` or `GdprRecord` in
the spine is a bug; the same concept expressed as "Compass asserts every
MiFID-reportable entry carries `Synced { max_divergence ≤ 100µs }`" is correct.

**3. If the spine lacks a primitive you need, generalise — do not work around.**
The promotion rule is the rule of three: a primitive earns its place in the
spine at the *second* real consumer, never the first. If your project is the
first to need something, build it in your repo. If it is the second (EOS already
needed it, or another product did), open a spine PR that generalises it to a
mechanism-neutral primitive. What gets shared is the *fact* that something
happened and its evidence shape, never the mechanism that produced it. This is
exactly how trusted time, the hasher-port, and safe-math newtypes reached the
spine from EOS.

**4. Wire the spine ports; inject through `Config`.** Each project supplies its
own implementations of the spine's port traits — `Clock`, `AuditLogger`, the
`Hasher` the chain runs over, and (runtime consumers) storage `Backend` and
`Origin` extraction. You choose them per deployment and inject them through the
`Config` seam / `RuntimeBuilder`; you never reach for `std::time::SystemTime` or
a hardcoded BLAKE3 call directly.

Two choices recur and are worth stating explicitly per project:

- **Which `Clock`.** Every audit-relevant event carries a `TrustedInstant`, and
  the load-bearing field is `Traceability` — how far the reading might be from
  UTC, not which mechanism produced it. A hosted service reads its own error
  bound from the OS; a bare-metal target reports `Unverified` until a disciplined
  source exists. Pick the `Clock` that can honestly self-report its bound.
- **Which `Hasher`.** BLAKE3 is the hosted default; EOS and other constrained
  targets use SHA-256. The chain logic is identical; only the port differs. Two
  chains built with different hashers are not interleavable, so a tool that
  verifies both must read the algorithm from each chain's header.

### The integration contracts

The versioned cross-layer interfaces — identity/SSO, Keyring PKI, the
Portal-to-host management protocol, Pulse agent telemetry, the Compass evidence
ingestion schema, and cross-layer data-subject erasure — live in the shared
**integration-contracts** document mirrored into the consuming repos. Themelio
supplies the *primitives* those contracts are built from (`Origin`, `Secret`,
the audit chain, `Erasable` + `DataSubjectId`); the contracts themselves are
product-side and versioned independently. When a contract changes, the change
lands in that document first, not in a Themelio type.

---

## Synthonyx EOS — spine-only, `no_std`

EOS is the purest consumer and the one that most sharply defines the boundary.
It is an experimental compliance-native OS (RISC-V, `no_std`, crate prefix
`seos-`) that depends on the spine **and nothing else in Themelio**.

**Depend like this** — the spine crate, no default features, no facade; enable
the `compliance` feature only if the taxonomy is used:

```toml
[dependencies]
themelio-foundation = { version = "0.1", default-features = false, features = ["compliance"] }
```

**Provide your own adapters for the spine ports.** Derive `TrustedInstant`'s
`wall_clock` from the platform RTC and `monotonic` from the CLINT timer; stamp
`Traceability::Unverified` under QEMU and graduate to `Synced { .. }` only on
hardware with a real disciplined source. Implement the `Hasher` port with
SHA-256 and your own `AuditLogger` sink against the persistence engine.

**Points of attention:**

- **Never pull the runtime model into the kernel.** The async `Dispatch`/RTM
  composition, `tokio`, the storage `Backend` — none of it belongs in a kernel.
  EOS re-derives its own mechanism (object model, `Capability<_>` type-state,
  the SOI ABI, measured boot, PMP fencing). Share the spine vocabulary, not the
  runtime. If a kernel module starts importing a `themelio-` crate other than
  the spine, that is the signal something is wrong.
- **You are the second consumer for several primitives, so you set the bar.**
  The spine is held to the union of EOS's and the runtime's strictest
  conventions because EOS imports it. When EOS needs a primitive the spine
  lacks, the path is a spine PR that generalises it — not a `seos-` fork of a
  spine type.
- **`monotonic` is boot-relative.** Do not serialise monotonic readings into a
  durable chain for cross-boot comparison; use them only for intra-chain
  anomaly detection (wall-clock regressing between consecutive entries). The
  epoch-marker hardening is deferred (ADR 0002) — honour it by convention for
  now and write the caveat where the chain is persisted.
- **SHA-256 vs BLAKE3 is a deliberate divergence, not drift.** Record the
  algorithm in the chain header so a cross-consumer verifier never assumes
  BLAKE3.

---

## Synthonyx Linux — system tooling, where trusted time becomes real

The hardened Debian distribution ships Rust compliance tooling (daemons, CLI
checks, evidence shippers). It sits between bare metal and the hosted world, so
the tier choice is **per tool**, not per project.

**Depend per tool:** a lean check that only classifies and hashes can take the
spine directly and stay `no_std`-disciplined; an evidence shipper that talks
HTTP and a database is a runtime consumer and takes the facade with the features
it needs (`audit`, `storage-postgres`, `tracing`).

**Points of attention:**

- **This is where `SyncSource` stops being theoretical.** The distro is the
  layer that actually configures time discipline — chrony/NTP, `ptp4l`/PTP, or a
  GNSS source — and hardens it. That configuration is what lets a hosted `Clock`
  on this platform report `Synced { source, max_divergence }` instead of
  `Unverified`. Treat "the platform can attest its time bound" as a distro
  deliverable that Sovereign and Compass then inherit; if the distro leaves the
  clock undisciplined, every service on it is honestly `Unverified`, and the
  audit evidence will say so.
- **It is the platform Sovereign runs on.** Keep the compliance tooling's audit
  output in the same chain vocabulary (same `AuditLogger` evidence shape) so
  host-level and application-level evidence compose for Compass rather than
  living in two incompatible formats.
- **Resist a "Synthonyx Linux" type in the spine.** Host-hardening specifics
  (CIS-style benchmark results, package-state attestations) are product
  evidence expressed over the spine primitives, not new spine types — unless a
  second consumer independently needs the same primitive.

---

## Compass — the GRC beachhead that proves the spine

Compass is the governance/risk/compliance product, the planned commercial
beachhead that launches before the full suite, and — deliberately — the **first
real vertical built against the spine**. Its job in the architecture is to keep
the spine honest: a revenue product, not just EOS and examples, shapes what the
spine needs to be before any of it is declared stable.

**Depend like this** — facade plus the runtime crates a GRC service needs:

```toml
[dependencies]
themelio = { version = "0.1", features = [
    "compliance", "audit", "tracing", "runtime",
    "storage-postgres", "api-axum",
] }
```

**Compass is the heaviest user of the `compliance` taxonomy and the audit chain.**
Regulation → control → evidence mapping is Compass's domain. The framework
profiles live here: Compass is where "MiFID-reportable entries must carry
`Synced { max_divergence ≤ 100µs }`", "GDPR Art. 17 erasure must complete within
the statutory window", and "DORA major-incident evidence must be present and
classified" are expressed — as predicates over the audit evidence the spine
recorded, in Compass's own control catalogue.

**Points of attention:**

- **Two matrices, kept distinct.** Themelio's `docs/compliance.md` maps
  regulation → *primitive* → layer → test at the **library** level. Compass has
  its own product-level control mapping that profiles those primitives into
  customer-facing controls. Do not collapse them; the library matrix proves the
  primitive exists and is tested, the Compass catalogue proves a customer's
  obligation is met.
- **Compass is the arbiter of whether a spine abstraction is right.** If Compass
  needs something the spine cannot express, the question is "is this a missing
  *primitive* (generalise it) or missing *policy* (build it in Compass)?" Default
  to policy-in-Compass; promote to the spine only when a second consumer needs
  the same primitive. Adding a Compass-shaped type to the spine to save a day is
  the failure mode this product exists to prevent.
- **Compass owns the evidence-ingestion contract.** Pulse telemetry and
  host/application audit chains flow into Compass per the versioned ingestion
  schema in the integration-contracts document. Keep ingestion tolerant of
  schema versions; evidence outlives any one release.
- **Compass appears twice.** It ships standalone first and later as a module
  within Sovereign. Build it as a clean runtime consumer so the same crate
  composes into the suite without a rewrite.

---

## Synthonyx Sovereign — the full suite, heaviest runtime consumer

Sovereign is the EU-sovereign digital workplace stack (Disk, Mail, Project,
Knowledge, Meet, Talk, Keyring, Portal, Console, Seal, Pulse, Compass). The Rust
backend is the Themelio consumer; it takes the full runtime tier and composes
many RTMs into a multi-service deployment.

**The Flutter frontend is not a Themelio consumer.** It talks to the Rust
backend over the `api-axum` HTTP/JSON edge. Keep the compliance surface in the
backend; the frontend sees only the Themelio-defined wire API, never adapter or
spine types.

**Reuse the sanctioned externals; do not rewrite them.** Identity is Keycloak
plus distro LDAP; chat is Zulip; plus OpenVPN, Collabora, and the OS-level MTA.
Themelio supplies the compliance spine these are wired against, not a
replacement for them. Concretely:

- **Identity.** `Origin` comes from Keycloak-issued tokens. Sovereign provides
  an `Origin` extractor that maps Keycloak/LDAP claims onto `BaseOrigin<P>`
  (`System`/`Service`/`User`/`Anonymous`). Do not rewrite identity; map into the
  spine's `OriginTrait` per the identity/SSO contract.
- **Secrets / PKI.** Keyring is the secrets-and-PKI plane, built on the spine's
  `Secret<T: Zeroize>` and the Keyring PKI contract.
- **Control planes.** Portal (in-deployment control plane) and Console
  (operator/deployment plane) are architecturally distinct and communicate over
  the Portal-to-host management protocol contract — do not conflate them.
- **Resilience.** Pulse emits operational telemetry per the Pulse agent
  telemetry contract, feeding Compass's evidence ingestion (DORA).

**Points of attention:**

- **The communication-security posture is enforced by spine primitives.**
  Server-side encryption with org-held keys and zero Synthonyx access under
  self-operate mode means the audit chain and `Secret`/`Pii` discipline must
  hold the line: secrets and personal data never land in an audit entry in
  cleartext. This is a by-construction guarantee, not a review checklist — lean
  on `Secret<T: Zeroize>` and the redaction path rather than hand-auditing.
- **Cross-layer erasure is a cascade, and a contract.** A GDPR Art. 17 request
  must propagate across every product holding the subject's data (Disk, Mail,
  Knowledge, …). The spine gives `Erasable` + `DataSubjectId`; Sovereign wires
  the cascade per the cross-layer data-subject-erasure contract. Test the
  cascade end-to-end, not per product in isolation.
- **License direction stays clean.** Sovereign is AGPL-3.0 + CLA precisely
  because it only *consumes* the permissive spine. Keep every Themelio
  dependency permissive; never let an AGPL obligation flow back toward the
  spine.
- **One process, one runtime, many RTMs.** Compose products as RTMs behind the
  `RuntimeBuilder`; split into sidecars at process boundaries only where a
  deployment needs it. The RTM itself does not change between embedded and
  sidecar — that is the point of the seam.

---

## Cross-cutting points of attention (all consumers)

- **The promotion rule is the discipline that keeps the spine small.** Purity is
  necessary but not sufficient: a clean, reusable type with one consumer still
  stays with that consumer until a second one needs it. When in doubt, keep it
  in your repo.
- **Time is `TrustedInstant`, hashing is the `Hasher` port — everywhere.** No
  bare `SystemTime::now()`, no hardcoded hash primitive, in any consumer. The
  honesty of the audit evidence depends on every consumer reporting its real
  time bound and recording its hash algorithm.
- **Evidence shape is shared; mechanism is not.** Host tooling, the kernel, and
  the application tier should emit audit evidence in the same vocabulary so it
  composes for Compass — while each keeps its own mechanism entirely private.
- **Pre-`1.0`, the spine API can break on minor bumps.** Pin the spine version
  in each consumer and bump deliberately; the `0.x` track signals exactly this.
- **A new consumer is not a reason to change the spine.** It is a reason to
  re-run the four rules above. Most of what a new product needs is policy it
  expresses over primitives that already exist.
