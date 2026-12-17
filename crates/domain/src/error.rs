use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("medicamento inválido: {0}")]
    InvalidMedication(String),
    #[error("la dosis no corresponde a la pauta del medicamento")]
    DoseNotScheduled,
    #[error("el evento no corresponde al perfil")]
    ProfileMismatch,
    #[error("evento inválido: {0}")]
    InvalidEvent(String),
}
