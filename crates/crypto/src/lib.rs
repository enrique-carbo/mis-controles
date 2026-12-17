//! Criptografía de MisControles: AEAD, KDF, envelopes DEK/KEK y BIP-39.

pub mod envelope;
pub mod error;
pub mod kdf;
pub mod recovery;

pub use envelope::{
    generate_dek, open_dek, seal_dek, seal_dek_with_params, Envelope, ENVELOPE_VERSION,
};
pub use error::CryptoError;
pub use kdf::{derive_kek, validate_pin, KdfParams, MIN_PIN_LENGTH};
pub use recovery::{
    generate_recovery_phrase, normalize_recovery_phrase, open_dek_with_recovery_phrase,
    seal_dek_with_recovery_phrase, RECOVERY_WORD_COUNT,
};
