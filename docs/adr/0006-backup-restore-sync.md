# ADR-0006 — Backup/restore local y estrategia de sync

- **Estado:** aceptado; Modo A implementado en Fase 1, Modo B diferido a Fase 4.
- **Fecha:** 2026-12.

## Contexto

Local-first implica que el paciente pueda respaldar y recuperar sus datos sin
servidor. Más adelante querrá sincronizar entre dispositivos/familiares sin que
el operador del backend pueda leer datos clínicos. Necesitamos una estrategia
que no bloquee el MVP y que no obligue a rediseñar el modelo después.

## Decisión

### Modo A — backup/restore `.zip` (implementado)
- `create_backup` arma un `.zip` con:
  - `manifest.json` (formato, fecha, app)
  - `miscontroles.db` (SQLCipher ya cifrada)
  - `vault.envelope.json` (DEK envuelta por PIN)
  - `admin_recovery.enc` (DEK envuelta por frase BIP-39)
- `restore_backup`:
  - acepta PIN o frase (con frase exige PIN nuevo y reenvuelve la DEK);
  - valida manifiesto/versión y prueba la DEK + base en archivo temporal antes
    de reemplazar el vault local;
  - invalida la entrada del Keystore Android para no dejar una DEK vieja.
- El zip no agrega cifrado propio: la confidencialidad depende de SQLCipher y de
  los envelopes; el manifiesto no contiene datos clínicos.

### Modo B — sync (Fase 4, no implementado)
- **Outbox `sync_queue`:** cada escritura encola en la misma transacción.
- **Relé ciego:** solo blobs cifrados y metadatos mínimos (id opaco, versión,
  timestamp servidor, tamaño); nunca plaintext ni DEK.
- **Resolución:** unión de eventos append-only + LWW con reloj de servidor para
  entidades mutables + tombstones para borrados.
- **IDs UUIDv7** generados en cliente; versión de esquema en cada sobre.
- **Topologías:** mismo motor para un escritor (tablet) o multi-escritor
  (teléfonos); enrolamiento por código y Keystore por dispositivo.

## Consecuencias

- Positivas: recuperación completa hoy sin servidor; base cifrada portable;
  diseño de outbox/tombstones ya compatible con eventos inmutables.
- Negativas: el backup es manual (no hay backup automático); la seguridad del
  backup depende de la fortaleza del PIN/frase; sync agrega complejidad de
  conflictos/migraciones que se difiere hasta tener MVP validado.
- No hay adjuntos binarios que sincronizar (fuera de alcance definitivo).

## Alternativas descartadas

- Backup en la nube desde el inicio: contradice privacidad y agrega operación.
- Sync P2P directo: complica NAT/offline y no resuelve familiar remoto.
- Resolver conflictos con CRDT general: sobredimensionado para eventos
  inmutables + LWW de entidades mutables.
