//! Sensitive material (ADR 0007).
//!
//! [`Secret<T>`] wraps a credential or key so it cannot leak by accident: its
//! [`Debug`] is redacted, it is never serialisable, and it scrubs `T` on drop
//! through the [`Zeroize`] port.
//!
//! `Zeroize` is a **port**, like [`Hasher`](crate::audit::Hasher): the spine
//! defines the trait and ships best-effort safe impls, but — being
//! `forbid(unsafe_code)` — it cannot do the volatile writes that make scrubbing
//! airtight. A consumer needing the hardened guarantee implements `Zeroize` via
//! the audited `zeroize` crate. The spine guarantees the *shape* (redacted, no
//! serde, scrub-attempted-on-drop); the consumer chooses the *strength*.

use alloc::vec::Vec;
use core::fmt;

/// Scrubs a value's bytes from memory.
///
/// The spine's built-in impls overwrite with zero and pass the buffer through
/// [`core::hint::black_box`] to discourage dead-store elimination — **best
/// effort**, not a volatile guarantee (the spine forbids `unsafe`). Implement
/// this via the `zeroize` crate where a hardened scrub is required.
pub trait Zeroize {
    /// Overwrite `self` with zero.
    fn zeroize(&mut self);
}

macro_rules! impl_zeroize_int {
    ($($t:ty),* $(,)?) => {
        $(
            impl Zeroize for $t {
                fn zeroize(&mut self) {
                    *self = 0;
                    let _ = core::hint::black_box(*self);
                }
            }
        )*
    };
}

impl_zeroize_int!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
);

impl Zeroize for [u8] {
    fn zeroize(&mut self) {
        self.fill(0);
        let _ = core::hint::black_box(&*self);
    }
}

impl<const N: usize> Zeroize for [u8; N] {
    fn zeroize(&mut self) {
        self.fill(0);
        let _ = core::hint::black_box(&*self);
    }
}

impl Zeroize for Vec<u8> {
    fn zeroize(&mut self) {
        self.fill(0);
        self.clear();
        let _ = core::hint::black_box(&*self);
    }
}

/// A wrapper that keeps sensitive material from leaking.
///
/// - [`Debug`] prints `Secret(<redacted>)` — never the value, and without
///   requiring `T: Debug`.
/// - It implements **no** `Serialize` (a credential must never serialise; a
///   `trybuild` test enforces this even under the `serde` feature).
/// - On drop it calls [`Zeroize::zeroize`] (best-effort; see the module docs).
///
/// Access is deliberately explicit through [`expose_secret`](Secret::expose_secret).
///
/// `Secret` is never serialisable — even with the `serde` feature on, this does
/// not compile (a credential must never reach the wire):
///
/// ```compile_fail
/// use themelio_foundation::secret::Secret;
/// fn needs_serialize<T: serde::Serialize>(_value: &T) {}
/// needs_serialize(&Secret::new(1_u64));
/// ```
///
/// It likewise implements no `Display`, so it cannot be interpolated into a
/// message:
///
/// ```compile_fail
/// let secret = themelio_foundation::secret::Secret::new(1_u64);
/// let _ = format!("{secret}");
/// ```
pub struct Secret<T: Zeroize>(T);

impl<T: Zeroize> Secret<T> {
    /// Wrap `value`.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Borrow the wrapped value. Named to make exposure an explicit, greppable
    /// act at every call site.
    #[must_use]
    pub fn expose_secret(&self) -> &T {
        &self.0
    }
}

impl<T: Zeroize> Drop for Secret<T> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl<T: Zeroize> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}
