use mc_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("error de base de datos: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("error de migración: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("error de serialización: {0}")]
    Json(#[from] serde_json::Error),
    #[error("error de dominio: {0}")]
    Domain(#[from] DomainError),
    #[error("dato inválido: {0}")]
    InvalidData(String),
}
