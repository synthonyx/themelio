# ADR 0007 — Zeroize as a spine port

- Status: accepted
- Date: 2026-06-08

## Context

`Secret<T>` must scrub its contents from memory when dropped, so a credential
or key does not linger on the heap/stack after use. The canonical Rust tool is
the `zeroize` crate, which overwrites memory with volatile writes plus a
compiler fence so the writes cannot be optimised away. But the spine is
`#![no_std]`, **dependency-free**, and `forbid(unsafe_code)` — and volatile
writes require `unsafe`. We need `Secret<T>` in the spine (the auth path,
Keyring, EOS all consume it) without pulling a dependency or `unsafe` into it.

## Decision

Make zeroization a **port**, exactly as hashing is (ADR 0003). The spine defines:

```rust
pub trait Zeroize {
    fn zeroize(&mut self);
}
```

`Secret<T: Zeroize>` calls `T::zeroize()` in its `Drop`. The spine ships
**best-effort** `Zeroize` impls for the types it can scrub in safe code —
integers, `[u8; N]`, `&mut [u8]`, `alloc::vec::Vec<u8>` — overwriting the bytes
with zero and then passing the buffer through `core::hint::black_box` to
discourage dead-store elimination.

The honest limitation, stated plainly: **`black_box` is a hint, not a
guarantee, and `forbid(unsafe_code)` rules out the volatile writes + fence that
make zeroization airtight.** A consumer that needs the hardened guarantee
implements `Zeroize` for its secret types via the audited `zeroize` crate (in
the runtime tier or its own crate) — the same way a consumer picks BLAKE3 vs
SHA-256 for the `Hasher` port. The spine guarantees the *shape* (a `Secret`
always attempts to scrub on drop, never logs, never serialises); the *strength*
of the scrub is the consumer's port choice.

Types that cannot be scrubbed in safe code (`String` exposes no safe `&mut [u8]`)
get no built-in impl; wrap the bytes (`Secret<Vec<u8>>`) or supply a
`zeroize`-backed impl.

## Consequences

- The spine stays `no_std`, dependency-free, and `forbid(unsafe_code)`; the
  `zeroize` crate never enters it.
- `Secret<T>`'s redaction (`Debug`) and no-serialise guarantees are absolute and
  spine-enforced; the memory-scrub guarantee is best-effort in the spine and
  hardened by the consumer's port impl. This is documented on `Secret` itself so
  no one mistakes the spine default for a cryptographic guarantee.
- Mirrors ADR 0003: mechanism-neutral port in the spine, strength chosen by the
  consumer. EOS and a hosted service share the `Secret<T>` *vocabulary* while
  each picks its own zeroization strength.
