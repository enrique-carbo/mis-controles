use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl From<mc_db::DbError> for CommandError {
    fn from(error: mc_db::DbError) -> Self {
        CommandError::new("db_error", error.to_string())
    }
}

impl From<mc_crypto::CryptoError> for CommandError {
    fn from(error: mc_crypto::CryptoError) -> Self {
        let code = match error {
            mc_crypto::CryptoError::Decrypt => "invalid_pin",
            mc_crypto::CryptoError::InvalidPin(_) => "invalid_pin",
            mc_crypto::CryptoError::InvalidRecoveryPhrase(_) => "invalid_phrase",
            _ => "crypto_error",
        };
        CommandError::new(code, error.to_string())
    }
}

impl From<mc_domain::DomainError> for CommandError {
    fn from(error: mc_domain::DomainError) -> Self {
        CommandError::new("validation_error", error.to_string())
    }
}

impl From<std::io::Error> for CommandError {
    fn from(error: std::io::Error) -> Self {
        CommandError::new("io_error", error.to_string())
    }
}

impl From<serde_json::Error> for CommandError {
    fn from(error: serde_json::Error) -> Self {
        CommandError::new("json_error", error.to_string())
    }
}
