# ADR 0006 — Reject the WASM Component Model tier

- Status: accepted
- Date: 2026-06-08

## Context

An early draft of Themelio included a WebAssembly Component Model tier —
`themelio-wit`, `themelio-interfaces`, `themelio-wasm-guest`,
`themelio-wasm-host` — for running RTMs as sandboxed `wasm32-wasip2` components
loaded by a `wasmtime` host, with WIT-defined capability sets. The goal was
in-process module isolation. This tier was carried into the spine/runtime
rebuild scaffold from the original source documents without being
re-evaluated. The isolation strategy had in fact already been reconsidered:
sandboxing is better provided by a process/container boundary than by an
in-process WASM sandbox.

## Decision

Remove the WASM Component Model tier entirely. RTM isolation is provided at
deployment time by process and container boundaries — the sidecar transport
plus podman — not by an in-process WASM sandbox. Themelio's responsibility ends
at the sidecar transport abstraction; isolation beyond that is a deployment
property of how the operator runs the sidecars.

## Consequences

- **Stronger isolation.** A real kernel/process boundary is a stronger and more
  auditable guarantee than an in-process WASM sandbox.
- **Lower complexity.** No `cargo-component`, WIT bindings, `wasm32-wasip2`
  target, host/guest glue, or the WASM verify CI cluster to build and maintain.
- **Operational fit.** Regulated enterprises already run containers. "A
  separate container with a process boundary" is an isolation story that is easy
  to explain to an auditor; "a WebAssembly component sandbox" is not. It also
  composes with the sidecar transport Themelio builds anyway.
- **Isolation leaves the code model.** Module isolation is now a deployment
  concern, not a Themelio primitive. The matrix row that mapped module isolation
  to a WASM host is removed; the underlying regulatory requirement is met by
  deployment and recorded in the product / Compass compliance story, not in
  Themelio's matrix.
- The four WASM crates, the `wasm-component` CI job, the WIT versioning steps in
  the release process, and the WASM guide/architecture sections are removed.
  `wasmtime` may remain in the spine-purity denylists as a defensive guard.
- Reversing this decision requires a superseding ADR.
