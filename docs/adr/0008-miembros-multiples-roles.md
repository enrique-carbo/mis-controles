# ADR-0008 — Miembros múltiples, roles y política biométrica

- **Estado:** aceptado; implementado y validado en dispositivo real (TCL 408,
  Android 12): restauración, Admin/Editor/Viewer, relevo entre editores,
  revocación y flujo biométrico `any_member`. El rate limiting de PIN se agregó
  en ADR-0009 y la rotación de DEK queda diferida fuera del MVP.
- **Fecha:** 2026-12.

## Contexto

En Fase 1 había un solo `Member` Admin con `vault.envelope.json` (un único
envelope de la DEK). En casa con cuidadores o institución varias personas
comparten el dispositivo y deben tener PIN propio, rol y autoría confiable sin
compartir credenciales. La biometría del dispositivo no identifica persona, por
lo que no puede asignar autoría.

## Decisión

- **Envelopes por miembro:** la DEK se envuelve con el PIN de cada miembro en
  `member_<member_id>.enc` (AAD `envelope:member:<member_id>|vault:default`).
  `admin_recovery.enc` sigue siendo la recuperación BIP-39 del Admin.
- **Compatibilidad Fase 1:** al desbloquear un vault con `vault.envelope.json`
  legado se migra automáticamente a `member_<admin_id>.enc` usando el mismo
  PIN/DEK y se elimina el archivo legado. Los backups `.zip` formato 1 siguen
  siendo restaurables; los nuevos usan formato 2 con `members/member_<id>.enc`.
- **Desbloqueo por PIN:** el comando `unlock_vault(pin)` prueba el PIN contra
  los envelopes de miembros presentes; el que abre identifica al miembro de la
  sesión (autoría `recorded_by`). Un miembro revocado no puede iniciar sesión.
- **Roles:** `admin`, `editor`, `viewer`.
  - `admin`: configura perfil, medicamentos, miembros, política, backups,
    recuperación y biometría.
  - `editor`: registra tomas, mediciones y notas; consulta y exporta.
  - `viewer`: solo consulta y exporta.
  - La UI oculta acciones no permitidas y **los comandos Tauri validan el rol**
    (además de la naturaleza advisory del modelo de claves).
  - Siempre debe quedar al menos un Admin activo; no se puede cambiar el rol ni
    revocar el propio miembro; revocar conserva el registro para autoría
    histórica y elimina su envelope.
- **Gestión (solo Admin):** `list_members`, `create_member` (nombre, rol, PIN),
  `update_member_role`, `reset_member_pin`, `revoke_member`.
- **Política biométrica:** `device_policy.json` con `biometric_unlock`:
  `disabled` | `admin_only` (default) | `any_member`.
  - `admin_only`: el Keystore desbloquea directo como Admin.
  - `any_member`: el Keystore libera la DEK pero exige elegir miembro + PIN
    (`complete_keystore_unlock`), validando que la DEK coincida.
  - `disabled`: rechaza comandos de Keystore y borra la entrada al aplicarla.
- **Backups/restore:** formato 2 incluye todos los envelopes de miembros; el
  restore con PIN identifica al miembro cuyo envelope abrió; con frase pide PIN
  nuevo y reenvuelve el envelope del Admin; limpia la entrada del Keystore.
- **UI:** `MembersPanel` (solo Admin) debajo de la pestaña Informe: listar/crear
  miembros, cambiar rol, resetear PIN, revocar y configurar política biométrica.

## Consecuencias

- Positivas: un dispositivo compartido puede tener N cuidadores con PIN y
  autoría distinguible; la política biométrica respeta el principio “biometría
  no es identidad”; los vaults existentes migran solos.
- Negativas: `unlock_vault(pin)` deriva Argon2id por cada envelope hasta acertar
  (hasta N intentos); con muchos miembros puede agregarse selector explícito de
  miembro más adelante. El rate limiting de PIN se implementó en ADR-0009.
  Rotación de DEK diferida fuera del MVP (revocar borra el envelope pero la DEK
  no cambia).
- Los archivos de envelopes y `device_policy.json` son metadatos fuera de
  SQLCipher; no contienen datos clínicos, solo blobs cifrados y preferencia.

## Alternativas descartadas

- Guardar miembros/envelopes dentro de SQLCipher: imposible leer el envelope
  antes de desbloquear la base (dependencia circular).
- Seleccionar miembro con lista en texto plano: filtraría nombres fuera del
  cifrado; se prefiere PIN contra envelopes.
- Biometría por miembro: Android Keystore no distingue qué persona se
  autenticó; se descartó.
