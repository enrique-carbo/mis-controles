use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::CryptoError;
use crate::kdf::{derive_kek, validate_pin, KdfParams};

pub const ENVELOPE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub version: u32,
    pub kdf: KdfParams,
    /// Salt Argon2id en hex (16 bytes).
    pub salt: String,
    /// Nonce AES-GCM en hex (12 bytes).
    pub nonce: String,
    /// DEK cifrada + tag en hex.
    pub ciphertext: String,
}

pub fn generate_dek() -> [u8; 32] {
    let mut dek = [0u8; 32];
    OsRng.fill_bytes(&mut dek);
    dek
}

pub fn seal_dek(
    dek: &[u8; 32],
    pin: &str,
    aad: &str,
) -> Result<Envelope, CryptoError> {
    seal_dek_with_params(dek, pin, aad, KdfParams::default())
}

pub fn seal_dek_with_params(
    dek: &[u8; 32],
    pin: &str,
    aad: &str,
    params: KdfParams,
) -> Result<Envelope, CryptoError> {
    validate_pin(pin)?;
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let kek = derive_kek(pin, &salt, params)?;
    let cipher = Aes256Gcm::new_from_slice(&*kek).map_err(|_| CryptoError::Encrypt)?;

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: dek.as_slice(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::Encrypt)?;

    Ok(Envelope {
        version: ENVELOPE_VERSION,
        kdf: params,
        salt: hex::encode(salt),
        nonce: hex::encode(nonce_bytes),
        ciphertext: hex::encode(ciphertext),
    })
}

pub fn open_dek(
    envelope: &Envelope,
    pin: &str,
    aad: &str,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    if envelope.version != ENVELOPE_VERSION {
        return Err(CryptoError::InvalidEnvelope(format!(
            "versión no soportada: {}",
            envelope.version
        )));
    }
    let salt_bytes = hex::decode(&envelope.salt)
        .map_err(|_| CryptoError::InvalidEnvelope("salt inválido".into()))?;
    let salt: [u8; 16] = salt_bytes
        .try_into()
        .map_err(|_| CryptoError::InvalidEnvelope("salt inválido".into()))?;
    let nonce_bytes = hex::decode(&envelope.nonce)
        .map_err(|_| CryptoError::InvalidEnvelope("nonce inválido".into()))?;
    if nonce_bytes.len() != 12 {
        return Err(CryptoError::InvalidEnvelope("nonce inválido".into()));
    }
    let ciphertext = hex::decode(&envelope.ciphertext)
        .map_err(|_| CryptoError::InvalidEnvelope("ciphertext inválido".into()))?;

    let kek = derive_kek(pin, &salt, envelope.kdf)?;
    let cipher = Aes256Gcm::new_from_slice(&*kek).map_err(|_| CryptoError::Decrypt)?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext.as_slice(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::Decrypt)?;
    let dek: [u8; 32] = plaintext
        .try_into()
        .map_err(|_| CryptoError::InvalidEnvelope("tamaño de DEK inválido".into()))?;
    Ok(Zeroizing::new(dek))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_params() -> KdfParams {
        KdfParams {
            memory_kib: 4 * 1024,
            iterations: 1,
            parallelism: 1,
        }
    }

    #[test]
    fn seals_and_opens_dek() {
        let dek = generate_dek();
        let envelope = seal_dek_with_params(&dek, "123456", "envelope:admin", fast_params()).unwrap();
        let opened = open_dek(&envelope, "123456", "envelope:admin").unwrap();
        assert_eq!(*opened, dek);
    }

    #[test]
    fn rejects_wrong_pin_and_wrong_aad() {
        let dek = generate_dek();
        let envelope = seal_dek_with_params(&dek, "123456", "envelope:admin", fast_params()).unwrap();
        assert!(matches!(
            open_dek(&envelope, "654321", "envelope:admin"),
            Err(CryptoError::Decrypt)
        ));
        assert!(matches!(
            open_dek(&envelope, "123456", "envelope:otro"),
            Err(CryptoError::Decrypt)
        ));
    }

    #[test]
    fn rejects_short_pin() {
        let dek = generate_dek();
        assert!(matches!(
            seal_dek_with_params(&dek, "123", "envelope:admin", fast_params()),
            Err(CryptoError::InvalidPin(_))
        ));
    }
}
