# Glossary

Term and acronym reference for contributors. Updated for the two-tier rebuild
(see `docs/architecture.md`); terms that changed from the pre-rebuild design
are noted.

## Themelio terms

| Term | Definition |
|---|---|
| **Spine** | The `no_std`, synchronous, dependency-free tier: `themelio-foundation` (the regulatory taxonomy and numeric primitives are its default-off `compliance` / `primitives` feature modules — ADR 0025). The shared compliance vocabulary. Consumed by the hosted runtime and by external `no_std` consumers including EOS. |
| **Hosted runtime** | The `std`, async tier: everything that needs I/O, tokio, or heavy deps. Where `Dispatch`, storage backends, and the HTTP/sidecar edges live. |
| **`themelio-foundation`** | The core spine crate. *(Was called "the Kernel"; that framing is retired — it is the spine, and "kernel" now refers to EOS.)* |
| **RTM** (Runtime Module) | A unit of business logic. Declares an `Event`, `Error`, `Config` extension trait, dispatchable operations, and storage shape. A hosted-tier concept. |
| **Runtime composer** | Code (hand-written today, macro-generated later) that wires RTMs into a deployable service by implementing every `Config` trait on a concrete runtime type. |
| **`Config` seam** | The dependency-injection trait each RTM speaks. Definition lives in the spine; associated types (`Clock`, `Audit`, `Origin`, …) are supplied by a hosted composer or, for EOS, by the kernel's own impls. |
| **Dispatch** | A callable RTM entry point. `Dispatch<T: Config>` / `DispatchAsync<T: Config>`. *(Now a runtime-tier trait — moved out of the spine, which is synchronous.)* |
| **Origin** | Caller identity carried with every dispatch. `OriginTrait`; `BaseOrigin<P>` variants `System` / `Service` / `User` / `Anonymous`. Spine. |
| **Clock** | The trusted-time port: `fn now(&self) -> TrustedInstant`. *(Renamed from `TimeSource`; ADR 0002.)* |
| **`TrustedInstant`** | A time reading carrying `wall_clock`, `monotonic`, and a `Traceability` bound. Spine. |
| **`Traceability`** | How far a reading may be from UTC: `Unverified` or `Synced { source, max_divergence }`. The MiFID-RTS-25-relevant field. |
| **`Hasher` port** | The trait the audit chain is generic over. BLAKE3 hosted-default, SHA-256 in EOS. *(Was a hardcoded BLAKE3 chain; ADR 0003.)* |
| **Audit chain** | The hash chain produced by `FileAuditLogger`: each entry's `prev_hash` is the `Hasher` of the previous entry's canonical serialised form. |
| **Compliance primitive** | A mechanism-neutral spine type/trait that satisfies a regulatory requirement (`Secret`, `Pii`, `AuditLogger`, `Clock`, `CorrelationId`). Never framework-named. |
| **Compliance matrix** | `docs/compliance.md`. Maps regulation → primitive → **layer** → test. `themelio-compliance-matrix-test` verifies it stays in sync with on-disk tests. |
| **EOS** | Synthonyx EOS — the experimental `no_std` RISC-V compliance OS (crate prefix `seos-`). An external consumer of the spine; its mechanism never enters Themelio. |
| **Sidecar** | An RTM/runtime in a separate process behind an API adapter. Runtime tier. |

## Acronyms

| Acronym | Meaning |
|---|---|
| **AFIT** | `async fn` in trait (stable since Rust 1.75). Used by runtime-tier `DispatchAsync` / `Hooks`; never in the spine. |
| **BLAKE3** | The hosted-default hash backing the audit chain (now via the `Hasher` port). |
| **DORA** | EU Digital Operational Resilience Act (Reg. 2022/2554). |
| **ECSPR** | EU Crowdfunding Service Providers Regulation (Reg. (EU) 2020/1503). |
| **eIDAS** | EU Electronic ID, Authentication and Trust Services (Reg. 2024/1183 for 2.0). |
| **ENISA** | EU Agency for Cybersecurity. |
| **GDPR** | EU General Data Protection Regulation (Reg. 2016/679). |
| **MiFID II** | Markets in Financial Instruments Directive II (Dir. 2014/65/EU); RTS 25 covers clock synchronisation. |
| **NIS2** | EU Network and Information Systems Directive 2 (Reg. 2022/2555). |
| **PHC** | Password Hashing Competition string format used by Argon2 (`$argon2id$v=19$...`). |
| **PII** | Personally Identifiable Information; tagged via `Pii<T, C>`. |
| **PSD2 SCA** | Payment Services Directive 2, Strong Customer Authentication (RTS Reg. (EU) 2018/389). |
| **RTS 25** | Commission Delegated Regulation (EU) 2017/574 — MiFID II timestamp/clock-divergence standard. |
| **W3C trace context** | The `traceparent` HTTP header format for distributed tracing. |
