# ADR-0009 — Rate limiting de PIN y revisiones de pauta de medicación

- **Estado:** aceptado (implementado).
- **Fecha:** 2026-12.

## Contexto

Dos huecos de integridad/seguridad detectados después de Fase 2:

1. Editar un medicamento (pauta, dosis, tolerancia o fechas) reescribía también
   las dosis esperadas de fechas pasadas, porque la derivación usaba el estado
   actual del medicamento.
2. `unlock_vault` y `complete_keystore_unlock` permitían intentos ilimitados de
   PIN; aunque Argon2id encarece cada intento, faltaba un bloqueo progresivo.

## Decisión

### Revisiones de pauta (`medication_revisions`)
- Tabla `medication_revisions` con PK `(medication_id, effective_from)` y los
  campos que afectan la derivación: `dosage`, `schedule`, `tolerance_minutes`,
  `start_date`, `end_date`, `created_at`.
- Migración `0003_medication_revisions.sql` con backfill desde `medications`
  usando `start_date` como primera vigencia.
- `save_medication_version(medication, effective_from)` guarda el snapshot
  actual del medicamento y hace upsert de la revisión con esa vigencia.
  - Alta: `effective_from = start_date`.
  - Edición (comando Tauri): `effective_from = hoy` en la zona horaria del
    perfil; editar dos veces el mismo día actualiza esa revisión.
- Dominio: `Medication.revisions` (vacío = legado, usa campos actuales);
  `effective_for_date` elige la revisión con mayor `effective_from <= fecha`.
  La derivación de dosis, `is_active_on`, `classify_dose` (tolerancia) y
  `dose_for_instant` usan esa revisión. Los eventos registrados conservan su
  snapshot de dosis.
- UI: aviso al editar de que los cambios rigen desde hoy.

### Rate limiting de PIN
- Estado persistido en `pin_attempts.json` (`failed_attempts`, `locked_until`
  epoch segundos) dentro de `app_data_dir`.
- Tras 5 fallos consecutivos se bloquea con backoff exponencial: 30 s, 60 s,
  120 s… con tope de 15 minutos. Un desbloqueo exitoso limpia el contador.
- Se aplica en `unlock_vault`, `complete_keystore_unlock` y `restore_backup`
  cuando el método es PIN. `recover_vault_with_phrase`, `restore_backup` con
  frase y `init_vault` limpian el estado al completarse (la frase BIP-39 no se
  limita por intentos).
- Un mutex en `AppState` serializa los intentos para evitar carreras.
- Error de bloqueo con código `too_many_attempts` y segundos restantes; la UI
  muestra el mensaje de error existente.

## Consecuencias

- Positivas: el historial de dosis esperadas no cambia al editar una pauta;
  fuerza bruta de PIN se vuelve impracticable desde la app/dispositivo; el
  bloqueo sobrevive reinicios de la app.
- Negativas: la primera vez que se edita un medicamento legado se crea una
  revisión desde hoy (las fechas previas usan el backfill); si el usuario
  quisiera corregir una pauta retroactivamente no hay UI para editar
  `effective_from` (decisión conservadora de integridad). `pin_attempts.json`
  puede borrarse con acceso al filesystem del dispositivo, pero en ese escenario
  el atacante ya puede intentar offline contra los envelopes (Argon2id sigue
  siendo la barrera).
- El rate limit no se sincroniza entre dispositivos (cada dispositivo tiene su
  propio contador), consistente con el modelo local-first.
