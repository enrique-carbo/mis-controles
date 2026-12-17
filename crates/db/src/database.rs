use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::DbError;

pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Abre (o crea) la base cifrada con SQLCipher usando una DEK de 32 bytes.
    pub async fn open(path: impl AsRef<Path>, dek: &[u8; 32]) -> Result<Self, DbError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .pragma("key", raw_key_pragma(dek));

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

fn raw_key_pragma(dek: &[u8; 32]) -> String {
    format!("\"x'{}'\"", hex::encode(dek))
}

pub(crate) fn dt_to_millis(dt: DateTime<Utc>) -> i64 {
    dt.timestamp_millis()
}

pub(crate) fn millis_to_dt(millis: i64) -> Result<DateTime<Utc>, DbError> {
    DateTime::from_timestamp_millis(millis)
        .ok_or_else(|| DbError::InvalidData(format!("timestamp inválido: {millis}")))
}

pub(crate) fn opt_millis_to_dt(millis: Option<i64>) -> Result<Option<DateTime<Utc>>, DbError> {
    millis.map(millis_to_dt).transpose()
}

pub(crate) fn parse_uuid(value: &str) -> Result<Uuid, DbError> {
    Uuid::parse_str(value).map_err(|error| DbError::InvalidData(format!("uuid inválido: {error}")))
}

pub(crate) fn parse_tz(value: &str) -> Result<Tz, DbError> {
    Tz::from_str(value).map_err(|error| DbError::InvalidData(format!("zona horaria inválida: {error}")))
}
