use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::error::CryptoError;

pub const MIN_PIN_LENGTH: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            memory_kib: 64 * 1024,
            iterations: 3,
            parallelism: 1,
        }
    }
}

pub fn validate_pin(pin: &str) -> Result<(), CryptoError> {
    if pin.chars().count() < MIN_PIN_LENGTH {
        return Err(CryptoError::InvalidPin(format!(
            "debe tener al menos {MIN_PIN_LENGTH} caracteres"
        )));
    }
    Ok(())
}

/// Deriva una KEK de 32 bytes con Argon2id y normalización NFC del PIN.
pub fn derive_kek(
    pin: &str,
    salt: &[u8; 16],
    params: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(32),
    )
    .map_err(|error| CryptoError::InvalidKdfParams(error.to_string()))?;

    let normalized: String = pin.nfc().collect();
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(normalized.as_bytes(), salt, &mut *key)
        .map_err(|error| CryptoError::Kdf(error.to_string()))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_minimum_length() {
        assert!(validate_pin("12345").is_err());
        assert!(validate_pin("123456").is_ok());
    }

    #[test]
    fn normalizes_pin_to_nfc() {
        let params = KdfParams {
            memory_kib: 4 * 1024,
            iterations: 1,
            parallelism: 1,
        };
        let salt = [1u8; 16];
        let composed = derive_kek("pin\u{00e9}123", &salt, params).unwrap();
        let decomposed = derive_kek("pin e\u{0301}123".replace(' ', "").as_str(), &salt, params).unwrap();
        assert_eq!(*composed, *decomposed);
    }
}
