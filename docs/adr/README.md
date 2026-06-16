# Architecture Decision Records

Each ADR captures one decision, its context, and its consequences, so a future
contributor understands *why* — not just *what*. Add one before coding, as part
of scoping the work (the milestone-kickoff practice; see
[`../contributing/ai-assisted-development.md`](../contributing/ai-assisted-development.md)
for AI-tool support) for any non-trivial design choice, and list it here.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-spine-runtime-split.md) | Spine / runtime split | Accepted (crate enumeration superseded by [0025](0025-consolidate-to-five-crates.md); the split itself stands) |
| [0002](0002-trusted-time-in-spine.md) | Trusted time in the spine | Accepted |
| [0003](0003-hasher-parametric-audit-chain.md) | Hasher-parametric audit chain | Accepted |
| [0004](0004-audit-entry-shape-and-encoding.md) | AuditEntry shape and canonical encoding | Accepted |
| [0005](0005-async-dispatch-runtime-model.md) | Async dispatch / runtime model | Accepted |
| [0006](0006-reject-wasm-component-model.md) | Reject the WASM Component Model tier | Accepted |
| [0007](0007-zeroize-spine-port.md) | Zeroize as a spine port | Accepted |
| [0008](0008-pii-classification-and-erasure.md) | PII classification, optional-serde, erasure model | Accepted |
| [0009](0009-backend-erasure-and-tombstones.md) | Backend erasure & tombstone attribution | Accepted |
| [0010](0010-retention-by-age.md) | Retention-by-age via a clock-injected backend | Accepted |
| [0011](0011-password-hashing-argon2id.md) | Password hashing (Argon2id), concrete-only | Accepted |
| [0012](0012-mfa-possession-factor.md) | MFA possession factor (email code) | Accepted |
| [0013](0013-auth-sca-flow.md) | Auth SCA flow (library-mediated, stateless) | Accepted |
| [0014](0014-w3c-trace-context.md) | W3C trace context (SpanId + hex in spine, traceparent in runtime) | Accepted |
| [0015](0015-postgres-backend.md) | Postgres backend (async driver, clock-stamped, env-gated tests) | Accepted |
| [0016](0016-backend-subject-erasure-encryption.md) | Backend subject-erasure & encryption-at-rest | Accepted |
| [0017](0017-dora-incident-reporting-deadline.md) | DORA incident reporting: spine deadline primitive, no crate | Accepted |
| [0018](0018-http-adapter-shape.md) | HTTP adapter shape (typed dispatch router) | Accepted |
| [0019](0019-decimal-fixed-point-primitive.md) | Decimal fixed-point as a spine numeric primitive | Accepted |
| [0020](0020-money-type.md) | Money as a currency-tagged layer over Decimal | Accepted |
| [0021](0021-pause-lang.md) | Pause Themelio DSL development | Accepted (carried forward) |
| [0022](0022-internal-macro-layer.md) | Idiomatic flows via an internal macro layer | Accepted (direction; implementation deferred) |
| [0023](0023-boilerplate-layer.md) | The boilerplate layer | Accepted |
| [0024](0024-publish-github-mirror.md) | Publishing, the filtered GitHub mirror, and security exclusions | Accepted |
| [0025](0025-consolidate-to-five-crates.md) | Consolidate to five crates; heavy deps as features | Accepted |

**Numbering.** 0001–0003 are decisions of this rebuild; the rebuild's own ADRs
then run 0004 onward (the 0004–0025 range, less the carried-over 0021).
**0021** keeps the pre-rebuild "pause the DSL"
number's content but was bumped from 0020 to free 0020 for the Money type (the
`lang-park` branch references the decision, not the number).

Decisions that rest on an unconfirmed assumption are *also* tracked in
[`../review-register.md`](../review-register.md) and must be cleared before the
`1.0` tag — an ADR records what was decided; the register records what still
needs confirming.
