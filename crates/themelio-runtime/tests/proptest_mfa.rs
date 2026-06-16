#![cfg(feature = "mfa")]

//! Compliance proof: MFA code-length invariance (ADR 0012).
//!
//! Referenced by `docs/compliance.md` NIS2 Art. 21(2)(j) / ENISA: across the
//! supported 4..=9 digit lengths, `issue` produces a zero-padded decimal code
//! of exactly the configured length that verifies against its own challenge.

use proptest::prelude::*;
use themelio_runtime::mfa::{EmailCodeMechanism, MfaMechanism};

proptest! {
    #[test]
    fn code_length_invariance(digits in 4_usize..=9) {
        let mech = EmailCodeMechanism::new(digits);
        let issued = mech.issue().unwrap();
        let code = issued.secret.expose_secret();

        prop_assert_eq!(code.len(), digits);
        prop_assert!(code.iter().all(u8::is_ascii_digit));
        prop_assert!(mech.verify(&issued.challenge, &issued.secret).is_ok());
    }
}
