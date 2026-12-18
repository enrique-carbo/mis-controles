# ADR-0004 — Persistencia local: SQLCipher + sqlx

- **Estado:** aceptado (implementado en `mc-db`).
- **Fecha:** 2026-12.

## Contexto

Necesitamos persistencia transaccional local, cifrada en reposo, portable a
Android y desktop, con migraciones versionadas y sin exponer la base al
frontend. Las opciones principales eran SQLCipher y libsql. También hay que
resolver el cifrado al cross-compilar para Android.

## Decisión

- **SQLite cifrado con SQLCipher** a través de `sqlx` (`sqlite`), accedido
  únicamente desde `crates/db`.
- **`libsqlite3-sys` con feature `bundled-sqlcipher-vendored-openssl`**: compila
  SQLCipher + OpenSSL vendorizado con el NDK/compilador del target, evitando
  depender de librerías del host (necesario para Android y reproducible en CI).
- **Clave de base:** la DEK de 32 bytes se pasa como clave raw de SQLCipher
  (`PRAGMA key = "x'<hex>'"`), sin KDF adicional por conexión.
- **Esquema inicial:** `profiles`, `members`, `medications`, `events` con
  índices por perfil/fecha; migraciones SQL versionadas con `sqlx::migrate!`
  (`_sqlx_migrations`).
- **Serialización:** fechas en UTC como epoch millis; fechas locales como
  `YYYY-MM-DD`; pauta como JSON en `scheduled_times` con lectura compatible del
  formato legado (lista de horarios → `Daily`).
- **Tests:** integración con SQLite temporal cifrado verificando `PRAGMA
  cipher_version`, rechazo de clave incorrecta, ausencia de texto plano en disco
  y roundtrip de entidades/eventos.

## Consecuencias

- Positivas: transacciones ACID, archivo único fácil de respaldar, cifrado
  probado, builds Android reproducibles con OpenSSL vendorizado.
- Negativas: el APK crece por OpenSSL/SQLCipher; compilar Android es más lento
  la primera vez; SQLCipher obliga a mantener `libsqlite3-sys` alineado con
  `sqlx`.
- El backend queda desacoplado: cambiar de motor implicaría tocar solo `mc-db`.

## Alternativas descartadas

- `tauri-plugin-libsql` desde JS: viola la regla de que el frontend no toca DB.
- SQLite sin cifrar + cifrado a nivel campo: más superficie y riesgo de olvidar
  campos; SQLCipher cifra el archivo completo.
- libsql: descartado frente a SQLCipher por madurez del cifrado y afinidad con
  el stack Rust elegido.
