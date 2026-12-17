//! Persistencia cifrada: SQLCipher + `sqlx`, migraciones y repositorios.
//!
//! Es el único crate autorizado a abrir la base SQLite (ver `docs/DESIGN.md`).

pub mod database;
pub mod error;
pub mod events;
pub mod members;
pub mod medications;
pub mod profiles;

pub use database::Database;
pub use error::DbError;
