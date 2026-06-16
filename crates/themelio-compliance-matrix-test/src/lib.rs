//! Internal, never-published test crate that enforces the load-bearing
//! compliance matrix: `docs/compliance.md` and the on-disk `compliance_*.rs` /
//! `proptest_*.rs` test files must stay in sync. It has no library API — the
//! enforcement lives in `tests/`. See the `adding-a-compliance-primitive`
//! skill and `docs/compliance.md` ("Adding a new compliance test").

#![deny(missing_docs)]
