use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("PIN inválido: {0}")]
    InvalidPin(String),
    #[error("parámetros KDF inválidos: {0}")]
    InvalidKdfParams(String),
    #[error("error de KDF: {0}")]
    Kdf(String),
    #[error("error generando frase de recuperación: {0}")]
    Recovery(String),
    #[error("frase de recuperación inválida: {0}")]
    InvalidRecoveryPhrase(String),
    #[error("envelope inválido: {0}")]
    InvalidEnvelope(String),
    #[error("no se pudo cifrar")]
    Encrypt,
    #[error("no se pudo descifrar (PIN incorrecto o datos alterados)")]
    Decrypt,
}
