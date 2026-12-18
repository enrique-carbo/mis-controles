# ADR-0001 — Stack y arquitectura de workspace Rust

- **Estado:** aceptado (implementado en Fase 1).
- **Fecha:** 2026-12.

## Contexto

MisControles es una app local-first, mobile-first, con datos clínicos sensibles.
Necesitamos una UI rápida de iterar, un núcleo de dominio testeable, cifrado
fuerte y builds para Android/desktop sin acoplar la lógica a Tauri.

## Decisión

- **UI:** Tauri v2 + React 19 + TypeScript strict + Tailwind v4 + Zustand;
  íconos solo `lucide-react`; i18n con i18next (MVP en `es`).
- **Núcleo Rust en workspace** con crates separados y DAG sin ciclos:
  - `crates/crypto` (`mc-crypto`): AEAD, KDF, envelopes, BIP-39.
  - `crates/domain` (`mc-domain`): dominio puro (Vault, Profile, Member,
    Medication, Event, dosis derivadas, mediciones).
  - `crates/db` (`mc-db`): SQLCipher + `sqlx`, migraciones y repositorios.
  - `crates/export` (`mc-export`): `ReportModel` y PDF Typst.
  - `crates/sync` (`mc-sync`): reservado para Fase 4.
  - `src-tauri`: comandos delgados que orquestan crates y plugins.
- **Regla dura:** el frontend solo invoca comandos Tauri a través de
  `src/lib/commands.ts`; nunca toca DB, filesystem, Keystore ni plugins. Los
  plugins OS se usan únicamente desde Rust.
- **Plataformas:** Android (target principal), Windows y Linux. Desktop se
  enfoca en revisar/exportar.

## Consecuencias

- Positivas: límites explícitos entre módulos, tests unitarios por crate,
  compilación más paralela y cripto aislada.
- Negativas: más `Cargo.toml` y wiring de tipos entre crates; los DTOs de
  comandos se mantienen en `src-tauri` para no filtrar tipos Tauri al dominio.
- Si un tipo lo necesitan dos crates, vive en `mc-domain`; si aparece un ciclo,
  se mueve el tipo, no se acopla.

## Alternativas descartadas

- Un solo crate monolítico: más simple al inicio, pero mezcla cripto, DB y UI.
- Lógica de negocio en React: rompe testabilidad y seguridad; descartada.
- Flutter/React Native: descartados por el ecosistema Rust y reutilización de
  crates cripto/SQLCipher/Typst.
