use bip39::{Language, Mnemonic};
use zeroize::Zeroizing;

use crate::envelope::{open_dek, seal_dek};
use crate::error::CryptoError;
use crate::envelope::Envelope;

pub const RECOVERY_WORD_COUNT: usize = 12;

/// Genera una frase BIP-39 de 12 palabras en inglés (para recuperación del Admin).
pub fn generate_recovery_phrase() -> Result<String, CryptoError> {
    let mnemonic = Mnemonic::generate_in(Language::English, RECOVERY_WORD_COUNT)
        .map_err(|error| CryptoError::Recovery(error.to_string()))?;
    Ok(words(&mnemonic))
}

/// Normaliza (espacios/mayúsculas) y valida una frase BIP-39 en inglés.
pub fn normalize_recovery_phrase(phrase: &str) -> Result<String, CryptoError> {
    let normalized = phrase
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, &normalized)
        .map_err(|error| CryptoError::InvalidRecoveryPhrase(error.to_string()))?;
    Ok(words(&mnemonic))
}

fn words(mnemonic: &Mnemonic) -> String {
    mnemonic.words().collect::<Vec<_>>().join(" ")
}

pub fn seal_dek_with_recovery_phrase(
    dek: &[u8; 32],
    phrase: &str,
    aad: &str,
) -> Result<Envelope, CryptoError> {
    let normalized = normalize_recovery_phrase(phrase)?;
    seal_dek(dek, &normalized, aad)
}

pub fn open_dek_with_recovery_phrase(
    envelope: &Envelope,
    phrase: &str,
    aad: &str,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let normalized = normalize_recovery_phrase(phrase)?;
    open_dek(envelope, &normalized, aad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kdf::KdfParams;

    #[test]
    fn generates_12_word_phrase() {
        let phrase = generate_recovery_phrase().unwrap();
        assert_eq!(phrase.split_whitespace().count(), 12);
        assert_eq!(normalize_recovery_phrase(&phrase).unwrap(), phrase);
    }

    #[test]
    fn normalizes_case_and_spacing() {
        let phrase = generate_recovery_phrase().unwrap();
        let messy = format!("  {}  ", phrase.to_uppercase().replace(' ', "   "));
        assert_eq!(normalize_recovery_phrase(&messy).unwrap(), phrase);
    }

    #[test]
    fn rejects_invalid_phrase() {
        assert!(matches!(
            normalize_recovery_phrase("palabra1 palabra2"),
            Err(CryptoError::InvalidRecoveryPhrase(_))
        ));
        assert!(matches!(
            normalize_recovery_phrase("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon"),
            Err(CryptoError::InvalidRecoveryPhrase(_))
        ));
    }

    #[test]
    fn seals_and_opens_dek_with_phrase() {
        let dek = crate::envelope::generate_dek();
        let phrase = generate_recovery_phrase().unwrap();
        // Usamos parámetros rápidos solo para el test.
        let normalized = normalize_recovery_phrase(&phrase).unwrap();
        let envelope = crate::envelope::seal_dek_with_params(
            &dek,
            &normalized,
            "recovery:admin",
            KdfParams {
                memory_kib: 4 * 1024,
                iterations: 1,
                parallelism: 1,
            },
        )
        .unwrap();
        let opened = open_dek_with_recovery_phrase(&envelope, &phrase, "recovery:admin").unwrap();
        assert_eq!(*opened, dek);
        assert!(open_dek_with_recovery_phrase(
            &envelope,
            &generate_recovery_phrase().unwrap(),
            "recovery:admin"
        )
        .is_err());
    }
}
