//! Compliance proof: `Secret<T>` (ADR 0007).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 32 / ISO 27001 A.5.34 — secret handling (redacted, no serde).
//!   - ENISA — sensitive material is scrubbed.

use std::cell::Cell;
use std::rc::Rc;

use themelio_foundation::secret::{Secret, Zeroize};

// A `Zeroize` type that records, via a shared flag, that it was scrubbed.
struct Tracked(Rc<Cell<bool>>);

impl Zeroize for Tracked {
    fn zeroize(&mut self) {
        self.0.set(true);
    }
}

// GDPR Art. 32: a secret never appears in a log — Debug is redacted and does
// not require `T: Debug`.
#[test]
fn debug_is_redacted() {
    let secret = Secret::new(1_234_u64);
    let rendered = format!("{secret:?}");
    assert_eq!(rendered, "Secret(<redacted>)");
    assert!(!rendered.contains("1234"));
}

// Access is explicit and greppable.
#[test]
fn exposure_is_explicit() {
    let secret = Secret::new(42_u64);
    assert_eq!(*secret.expose_secret(), 42);
}

// ENISA / Art. 32: dropping a `Secret` scrubs its contents through the
// `Zeroize` port.
#[test]
fn drop_scrubs_through_the_port() {
    let scrubbed = Rc::new(Cell::new(false));
    {
        let _secret = Secret::new(Tracked(Rc::clone(&scrubbed)));
    }
    assert!(scrubbed.get(), "Secret::drop must call Zeroize::zeroize");
}

// The spine's best-effort `Zeroize` impls overwrite their bytes.
#[test]
fn builtin_zeroize_overwrites() {
    let mut word = 7_u32;
    word.zeroize();
    assert_eq!(word, 0);

    let mut array = [9_u8; 4];
    array.zeroize();
    assert_eq!(array, [0_u8; 4]);

    let mut bytes = vec![1_u8, 2, 3];
    bytes.zeroize();
    assert!(bytes.is_empty());
}
