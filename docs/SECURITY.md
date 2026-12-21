# MisControles — Seguridad

Modelo de amenazas, garantías y límites del diseño local-first. Describe lo que
protege la implementación actual y lo que no. Las decisiones puntuales están en
[`docs/adr/`](./adr/).

> **Estado:** Fases 1 y 2 implementadas y validadas en dispositivo real (TCL 408,
> Android 12). Fase 3 (Etapas 1–4) implementada en código con tests y CI propia,
> pendiente de validación en dispositivo (Etapa 5). Este documento refleja lo que
> existe hoy en código, no solo la intención de diseño. Licencia:
> AGPL-3.0-or-later (ver `LICENSE`).

## Activos a proteger

1. **Datos clínicos:** perfiles, medicación, tomas, mediciones y notas.
2. **DEK:** clave aleatoria de 32 bytes que cifra la base SQLCipher del vault.
3. **Credenciales:** PIN del miembro, frase de recuperación BIP-39 y envelopes
   que envuelven la DEK.
4. **Backups `.zip`:** contienen la base cifrada y los envelopes.
5. **Export PDF/Markdown:** informe legible con datos clínicos, **sin cifrar**.
6. **Clave del Android Keystore:** alias del dispositivo que guarda la DEK para
   desbloqueo biométrico.

## Modelo de amenazas

### Supuestos

- El dispositivo y su usuario son el perímetro de confianza mientras el vault
  está desbloqueado.
- El paciente es dueño de los datos; el cuidador/Admin los administra en el
  dispositivo.
- El backend de sync futuro (Fase 4) y cualquier intermediario de red son
  **no confiables**. El relé solo ve blobs cifrados y metadatos mínimos.
- No hay servidor de autenticación, recuperación de contraseña ni custodia de
  claves.
- La app no es un dispositivo médico ni reemplaza juicio clínico.

### Qué protege

- **Reposo en disco:** la base está cifrada con SQLCipher usando una DEK de 32
  bytes. Sin la DEK (o el PIN/frase/Keystore que la abren) el archivo
  `miscontroles.db` no es legible.
- **Envelopes de acceso:** la DEK se guarda envuelta con AES-256-GCM; la KEK se
  deriva del PIN con Argon2id (64 MiB, 3 iteraciones, p=1, salt de 16 bytes) y
  cada operación AEAD usa nonce aleatorio y AAD contextual obligatorio.
- **Recuperación:** la DEK también se envuelve con una frase BIP-39 de 12
  palabras en inglés (`admin_recovery.enc`) mediante Argon2id. Sin frase o PIN
  no se puede recuperar un vault del que no se tenga backup.
- **Claves en tránsito por IPC:** la DEK **nunca** cruza el IPC hacia JavaScript.
  El PIN y la frase se ingresan en la UI y viajan a los comandos Rust de
  desbloqueo/recuperación; no se persisten, loguean ni guardan en `localStorage`.
- **Memoria:** las claves en Rust se limpian con `Zeroize`/`Zeroizing` al salir
  de foco; el estado de sesión se descarta al bloquear el vault.
- **Keystore Android:** la DEK puede guardarse en el Android Keystore
  (`miscontroles.dek.v1`) protegida por autenticación biométrica del
  dispositivo. El Keystore **no identifica al miembro**; solo desbloquea el
  vault. Ver [ADR-0007](./adr/0007-android-keystore-biometria-share-sheet.md).
- **Backup `.zip`:** la base y los envelopes viajan dentro del zip; la base sigue
  cifrada por SQLCipher y la DEK sigue protegida por PIN/frase. Restaurar valida
  las credenciales y la base en un temporal antes de reemplazar el vault.
- **Relé ciego (Fase 4):** por diseño solo recibe sobres cifrados y metadatos de
  versión; no descifra ni necesita la DEK.
- **Miembros y roles (Fase 2):** cada miembro tiene su envelope
  `member_<id>.enc` envuelto con su PIN (AAD por miembro). Los comandos validan
  rol (`admin`/`editor`/`viewer`), la UI oculta acciones no permitidas y la
  autoría sale del `member_id` de la sesión. Revocar elimina el envelope y
  conserva el registro para autoría histórica. La DEK no rota al revocar.
- **Export:** el PDF y el Markdown se generan localmente con el catálogo de
  traducciones compartido; los gráficos de tendencia son SVG generados en Rust y
  embebidos en Typst sin librerías externas. No se sube nada a ningún servicio y
  el contenido exportado es texto plano. Sólo un `admin` activo puede generar o
  compartir informes; `editor` y `viewer` reciben `forbidden`.

### Qué NO protege

- **Dispositivo comprometido o rooteado:** malware con acceso al proceso, a la
  memoria desbloqueada o al Keystore puede leer datos mientras la sesión está
  abierta. No hay atestación ni anti-tampering.
- **Usuario desbloqueado:** los roles son *advisory*. Quien tiene la DEK (o la
  sesión abierta) puede leer todo el vault; la UI y el relé hacen cumplir roles
  en Fase 2, pero no son una barrera criptográfica contra el dueño del
  dispositivo.
- **Biometría como identidad:** cualquier persona con biometría enrolada en el
  dispositivo puede desbloquear la clave del Keystore. No prueba quién es el
  miembro ni asigna autoría. En tablet compartida ver política
  `device_policy.biometric_unlock` en DESIGN.md.
- **PIN débil / fuerza bruta offline:** si se extrae un envelope
  (`member_<id>.enc`), alguien puede intentar PINs offline contra Argon2id sin
  pasar por la app. El costo (64 MiB × 3) frena ataques masivos, pero un PIN
  corto sigue siendo atacable. Dentro de la app hay rate limiting persistido
  (`pin_attempts.json`): 5 fallos consecutivos bloquean con backoff exponencial
  30 s → 15 min; un acierto limpia el contador. Usar PIN de 6+ dígitos
  (idealmente más largo) o frase de recuperación cuando el riesgo de extracción
  sea alto.
- **Frase de recuperación comprometida:** 12 palabras estándar dan buena
  entropía, pero si se filtra junto con un backup, el vault queda expuesto. No se
  puede revocar sin rotar la DEK.
- **PDF/Markdown exportados:** son texto plano. La UI advierte antes de
  compartirlos; una vez compartidos por WhatsApp/mail/impresión quedan fuera del
  perímetro. El PDF no incluye metadatos del dispositivo (creator/timestamp).
- **Metadatos del backup:** `manifest.json` dentro del zip tiene formato, fecha y
  app; el zip no agrega cifrado propio más allá de la base SQLCipher y los
  envelopes.
- **Metadatos del relé (Fase 4):** identificadores opacos, versión, timestamp y
  tamaño pueden filtrar patrones de uso si el relé es observable; no se envía
  contenido clínico en claro.
- **Capturas de pantalla / portapapeles / notificaciones:** la app no bloquea
  capturas ni limpia el portapapeles; no usa notificaciones con contenido
  clínico.
- **Sync:** no implementado en Fase 1. El Modo A es backup/restore manual `.zip`;
  el Modo B (Fase 4) está diseñado pero no construido.

## Criptografía implementada

| Elemento | Implementación |
|---|---|
| Cifrado AEAD | AES-256-GCM (`aes-gcm`) |
| KDF | Argon2id 64 MiB, 3 iteraciones, p=1, salt 16 bytes (`argon2`) |
| Envelope | JSON con versión, parámetros KDF, salt, nonce y ciphertext en hex |
| AAD | Contexto estable por operación (`envelope:member:admin|vault:default`, `recovery:member:admin|vault:default`) |
| PIN | Mínimo 6 caracteres; normalización NFC |
| Recuperación | BIP-39 12 palabras inglés (`bip39`); normalización de espacios/mayúsculas |
| Memoria | `zeroize` / `Zeroizing` |
| Base local | SQLCipher vía `sqlx` en `mc-db`, OpenSSL vendorizado para Android |
| Keystore | `tauri-plugin-keystore`, alias `miscontroles.dek.v1`, solo desde Rust |

Detalle de decisiones: [ADR-0002](./adr/0002-criptografia-envelopes-bip39.md),
[ADR-0004](./adr/0004-sqlcipher-sqlx.md),
[ADR-0007](./adr/0007-android-keystore-biometria-share-sheet.md).

## Superficie de ataque y controles

- **Frontend:** sin acceso directo a DB, filesystem, Keystore ni plugins; solo
  invoca comandos a través de `src/lib/commands.ts`. Las variables clínicas se
  definen en config TS y el núcleo Rust valida invariantes/rangos del snapshot.
- **Comandos Tauri:** validan entrada, pertenencia al perfil y estado de sesión;
  nunca exponen DEK, PIN ni frase. Los plugins Android (Keystore/sharekit) se
  usan solo detrás de comandos Rust.
- **SQLCipher:** solo `crates/db` abre la base; migraciones versionadas; claves
  raw de 32 bytes derivadas de la DEK, sin KDF adicional por conexión.
- **Android:** `minSdk 28` (Android 9+) por requisito de `tauri-plugin-keystore`.
  La DEK se guarda cifrada por el Keystore y se recupera tras biometría; al
  restaurar un backup se **borra** la entrada anterior del Keystore.
- **CI:** compila y testea sin secretos; el APK release se firma con la keystore
  de desarrollo del template hasta configurar una firma release propia.
- **Fuera de alcance por diseño:** estudios, fotos o adjuntos binarios; menor
  superficie de datos y de almacenamiento.

## Operaciones sensibles

### Crear vault
Se genera una DEK aleatoria de 32 bytes, se envuelve con el PIN del Admin y con
la frase BIP-39 de recuperación, y se guardan `vault.envelope.json` y
`admin_recovery.enc`. La frase se muestra **una sola vez** durante la creación y
requiere confirmación explícita.

### Desbloquear
- **PIN:** Argon2id → KEK → AES-GCM abre envelope → DEK → SQLCipher. Los
  intentos fallidos se cuentan por dispositivo (también en
  `complete_keystore_unlock` y restore con PIN); tras 5 fallos hay bloqueo
  progresivo persistido. La frase BIP-39 no está limitada por intentos.
- **Biometría (Android):** Keystore recupera la DEK tras autenticación; no usa
  Argon2id. Fallback siempre disponible: PIN o frase.
- **Bloquear:** se descarta la sesión y se cierra el pool SQLCipher; las claves
  en memoria se limpian.

### Recuperar / restaurar
- **Recuperar acceso local con frase:** valida BIP-39, abre
  `admin_recovery.enc`, reenvuelve la DEK con un PIN nuevo y reemplaza
  `vault.envelope.json`. Si la frase es incorrecta no modifica nada.
- **Restaurar backup `.zip`:** exige PIN o frase (con frase pide PIN nuevo),
  valida manifiesto, formato y base temporal antes de reemplazar archivos;
  invalida la entrada del Keystore para evitar DEKs viejas.
- **Crear backup:** requiere sesión desbloqueada y `admin_recovery.enc` existente.

### Rotación / revocación
- **Cambiar PIN de miembro:** `reset_member_pin` (solo Admin) reenvuelve la DEK
  con el PIN nuevo en el envelope del miembro.
- **Revocar miembro:** `revoke_member` (solo Admin) marca `revoked_at` y borra
  su `member_<id>.enc`; los eventos pasados conservan `recorded_by`. No se puede
  revocar el propio miembro ni dejar el vault sin Admin activo.
- **Rotación de DEK:** diferida fuera del MVP; revocar un miembro no cambia la
  DEK (ver "Riesgos residuales y pendientes").
- **Regenerar frase:** reemplaza `admin_recovery.enc`; la frase anterior deja de
  servir. No rota la DEK.
- **Política biométrica:** `set_biometric_policy` (solo Admin) escribe
  `device_policy.json`; `disabled` elimina la entrada del Keystore. En
  `any_member` el desbloqueo biométrico exige luego miembro + PIN.

## Riesgos residuales y pendientes

- **Rotación de DEK (diferida fuera del MVP):** al revocar un miembro se borra su
  envelope pero la DEK no cambia. Si el miembro revocado ya extrajo la DEK o
  conserva un backup `.zip` anterior, puede seguir descifrando la base actual y
  las futuras (los backups viejos no se pueden invalidar igualmente). Mitigaciones
  operativas del MVP: revocar el acceso, resetear PINs de miembros y regenerar la
  frase BIP-39; en institución, wipe/re-provisión del dispositivo. La rotación
  completa (rekey SQLCipher + re-envoltura de miembros activos + nueva frase +
  reset de Keystore) queda como opción futura si el modelo de amenazas lo exige.
- **PIN de 6 dígitos:** el rate limiting protege la app pero no ataques offline
  sobre un envelope extraído; impulsar PIN más largo o frase.
- **Integridad de pautas:** las ediciones rigen desde la fecha de edición
  (`medication_revisions`); no hay UI para corregir una revisión retroactiva.
- Keystore release: configurar la keystore propia por secrets de CI y guardarla
  fuera del repo; si faltan secrets, CI usa una keystore de prueba y emite warning.
- Revisar dependencias alpha/rc (`tauri-plugin-keystore` alpha,
  `tauri-plugin-sharekit` rc) antes de release.
- Sync (Fase 4): definir autenticación del relé, tamaño mínimo de metadatos y
  protección contra replay/rollback de sobres.
- Auditoría externa de cripto antes de uso clínico real.

## Checklist de release

- [ ] Tests Rust (`cargo test --workspace`) y build frontend (`pnpm build`) verdes.
- [ ] Revisar que ningún secreto se loguee ni cruce el IPC fuera de los comandos
      de desbloqueo/recuperación.
- [ ] Probar en dispositivo Android real: Keystore/biometría, PIN, share sheet,
      backup/restore y recuperación BIP-39.
- [ ] Verificar que el PDF/Markdown exportados no tengan metadatos del dispositivo.
- [ ] Confirmar que `SECURITY.md` y ADRs reflejan cambios nuevos.
- [ ] Revisar dependencias nuevas y tamaño del APK release.
