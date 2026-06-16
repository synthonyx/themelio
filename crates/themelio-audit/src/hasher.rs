use themelio_foundation::audit::Hasher;

/// The BLAKE3 [`Hasher`] — Themelio's hosted default (ADR 0003).
///
/// A zero-sized marker; the chain is parameterised by it. A kernel consumer
/// supplies its own SHA-256 marker instead, sharing the same chain logic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Blake3;

impl Hasher for Blake3 {
    type Output = [u8; 32];

    fn hash(input: &[u8]) -> [u8; 32] {
        *blake3::hash(input).as_bytes()
    }
}
