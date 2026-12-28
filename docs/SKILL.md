---
name: miscontroles
description: Convenciones y arquitectura del proyecto MisControles. Usar cuando se trabaje en cualquier parte del código de la app: UI React, comandos Tauri, núcleo Rust, cripto, sync, export o build Android.
---

# MisControles — guía para agentes

App local-first de historia clínica personal y medicación crónica. Tauri v2 + React +
Rust + SQLite cifrado (SQLCipher + `sqlx`). Mobile-first (Android es target principal).

Toda la documentación técnica vive en `docs/`: `README.md` (completo),
`DESIGN.md`, `ROADMAP.md`, `SECURITY.md` y este `SKILL.md`; `LICENSE`
(AGPL-3.0-or-later) está en la raíz. El `README.md` de la raíz es el resumen
del proyecto y la puerta de entrada (incluye instalación y links a la guía de
usuario). Antes de una tarea, leer el `DESIGN.md` relevante.

## Reglas duras

1. **El frontend nunca toca el sistema operativo ni la base de datos.** Solo invoca
   comandos Tauri a través de `src/lib/commands.ts`. Si necesitás algo del OS, escribís
   un comando Rust. Los plugins de Tauri (Keystore, share sheet, notificaciones,
   archivos) se usan **solo desde Rust**, envueltos en comandos delgados.
2. **El cifrado y el sync viven en Rust.** La clave maestra (DEK) nunca cruza el IPC
   hacia JavaScript. El frontend pide "guardá esto" o "sincronizá"; no maneja claves.
   Nada de claves, PIN ni frases BIP-39 en `localStorage` ni en archivos planos.
3. **SQLite cifrado es SQLCipher + `sqlx`, solo desde `crates/db`.** No usar
   `tauri-plugin-libsql` ni acceso directo a DB desde JS.
4. **El servidor de sync es un tubo ciego.** Solo guarda blobs cifrados y metadatos
   de versión. Nunca ve plaintext. Nunca puede descifrar.
5. **Los eventos clínicos son inmutables.** Tomas de medicación, mediciones, notas.
   Corregir = agregar un evento `correction` con `corrects_event_id`, no editar el
   original. La autoría (`recorded_by`) sale del `member_id` de la sesión, nunca de
   la biometría.
6. **Mobile-first.** Layout fluido, barra inferior con 5 accesos principales y
   `NavigationDrawer` con menú hamburguesa para el resto de secciones (Notas,
   Informe, etc.), touch targets ≥ 44px,
   `env(safe-area-inset-*)`, `max-w-md` como default. El layout desktop se agrega
   con breakpoints `lg:` (sidebar de navegación, `max-w-5xl` y grillas de dos
   columnas), no al revés; tablet mantiene el layout mobile. Accesibilidad:
   contraste AA, escalado de texto, labels para lectores de pantalla.
7. **Nada de lógica de negocio en componentes React.** Los componentes muestran
   estado y disparan comandos. La lógica está en el núcleo Rust. La UI traduce
   códigos estables (`taken`, `omitted`, `late`) con i18n.
8. **Sin estudios, fotos ni adjuntos binarios.** Fuera de alcance definitivo. No
   agregar modelos, tablas, campos, storage ni UI para archivos.
9. **Biometría ≠ identidad de miembro.** El Keystore solo desbloquea la DEK del
   dispositivo; no distingue quién se autenticó. En tablet compartida respetar
   `device_policy.biometric_unlock` (`disabled` | `admin_only` | `any_member`) y
   exigir miembro + PIN para autoría. Detalle en `docs/DESIGN.md`.

## Estructura del repo

```
mis-controles/
├── docs/                   # documentación (vive toda acá)
│   ├── README.md
│   ├── DESIGN.md
│   ├── GUIAUSUARIO.md      # guía de uso para usuarios finales
│   ├── ROADMAP.md
│   ├── SKILL.md
│   ├── SECURITY.md         # modelo de amenazas y garantías
│   ├── AGENTS.md           # apunta a SKILL.md para agentes
│   ├── releases/           # notas de cada release (<tag>.md) + TEMPLATE.md
│   └── adr/                # ADR-0001 a ADR-0010
├── LICENSE                 # GNU AGPL-3.0-or-later
├── locales/                # catálogo compartido UI + export (es.json, en.json)
├── src/                    # React + TS + Tailwind (frontend)
│   ├── components/         # UI pura, sin lógica de negocio
│   ├── config/             # variables.ts: catálogo de variables clínicas
│   ├── features/           # una carpeta por dominio: medications, measurements, notes, export
│   ├── lib/                # wrappers tipados de invoke, hooks, utils
│   ├── i18n/               # i18next (carga locales/es.json y locales/en.json)
│   ├── types/              # VariableDefinition, CategoryDefinition, tipos IPC
│   └── styles/             # Tailwind, CSS variables de tema
├── src-tauri/              # Tauri + comandos delgados
│   ├── src/
│   │   ├── commands/       # un comando por operación, sin lógica
│   │   └── lib.rs          # wiring
│   └── Cargo.toml
├── crates/                 # workspace Rust SIN Tauri
│   ├── crypto/             # mc-crypto: AEAD, KDF, envelopes, BIP-39
│   ├── domain/             # mc-domain: entidades y reglas puras
│   ├── db/                 # mc-db: SQLCipher + sqlx, migraciones, repositorios
│   ├── sync/               # mc-sync: outbox, relé, resolución (Fase 4)
│   └── export/             # mc-export: ReportModel, i18n, Markdown, PDF Typst + gráficos SVG
```

**Regla de dependencias:** ningún crate del núcleo depende de Tauri; `src-tauri`
depende de los crates que necesite. `src/` (React) depende solo de comandos Tauri
expuestos, nunca de los crates Rust directamente.

**DAG de crates:** `mc-crypto` y `mc-domain` no dependen de otros crates internos;
`mc-db` → `mc-domain` + `mc-crypto`; `mc-export` → `mc-domain`; `mc-sync` →
`mc-db` + `mc-domain` + `mc-crypto`. Sin ciclos. Si un tipo es compartido, vive en
`mc-domain`. `crates/sync` se implementa en Fase 4.

## Modelo de dominio

```
Vault
 ├── admin_recovery.enc      # DEK envuelta por frase BIP-39 del Admin
 ├── members: Member[]       # admin | editor | viewer
 │    ├── member_id
 │    ├── role
 │    ├── revoked_at?        # soft-delete: conserva autoría histórica
 │    └── envelope: member_<id>.enc   # DEK envuelta por PIN del miembro
 └── profiles: Profile[]     # pacientes
      ├── datos básicos, alergias, contacto
      ├── medications[]      # con pauta horaria y zona horaria IANA
      ├── events[]           # append-only: dosis, mediciones, notas, correcciones
      └── export prefs
```

Cada **Event** tiene: `id` (UUIDv7 cliente), `type`, `profile_id`, `scheduled_at`,
`administered_at`, `status`, `recorded_by` (member_id), `created_at`,
`corrects_event_id`, `payload` (JSON cifrado con `version` de esquema interno; un
cambio de forma incrementa la versión y la lectura mantiene compatibilidad).

**Tipos de evento (`EventType`):**
- `medication_dose` — `status`: `taken` | `omitted` | `late` (códigos en inglés;
  i18n en UI/informe). `late` = registrada después de `scheduled_at + tolerancia`.
- `measurement` — `variable_id`, `values`, `context?`, snapshot de `labelKey`/`label`/`unit`.
- `note` — texto libre.
- `correction` — `corrects_event_id` + motivo/detalle. El original no se toca.

**No existe entidad "turno".** La vista de turno es un filtro de eventos por
`administered_at` + `recorded_by`. Las dosis pendientes se derivan de la pauta; no
se persisten como eventos.

## Variables clínicas configurables

Las variables viven en **`src/config/variables.ts`** (fuente única de la definición):
`CATEGORIES` (id, labelKey, emoji, descriptionKey, color) y `CLINICAL_VARIABLES:
VariableDefinition[]` (id, labelKey, category, inputType `number|composite|range`,
unit, icon de lucide-react, validation `{min,max,step}`, subFields para composite,
`constant` para variables que se cargan una vez como la altura).
Helpers: `getVariableById`, `getCategoryLabel`, `getUniqueCategories`. Los textos
visibles se resuelven con i18next desde `labelKey` en `es` y `en` (catálogo
compartido en `locales/`, con test de paridad de claves).

Los componentes de mediciones son genéricos: renderizan según `inputType`. El
payload de un evento `measurement` guarda `variable_id`, `values` (por `key` de
subField, o `value` si es simple), `context?` y snapshot de `labelKey`/`label`/`unit`.
El núcleo Rust no conoce variables de antemano: persiste y exporta cualquier variable
declarada en la config sin cambiar código Rust.

## Convenciones de código

**Rust:**
- Errores con `thiserror` en el núcleo, `anyhow` solo en binarios.
- `serde` para todos los tipos que cruzan el IPC.
- Crypto con `aes-gcm`, `argon2`, `bip39`, `zeroize` y `sha2`: AAD obligatorio con
  contexto estable, nonce aleatorio por escritura, `Zeroize` + `ZeroizeOnDrop` en
  claves, normalización NFC antes de derivar.
- Argon2id base: 64 MiB, 3 iteraciones, p=1. PIN mínimo 6 dígitos con rate limiting.
- Nunca `unwrap()`/`expect()` en código de producción. `?` y errores tipados.
- Tests unitarios en el mismo archivo (`#[cfg(test)] mod tests`).

**TypeScript/React:**
- TS `strict` siempre. Sin `any`.
- React 19: para `onSubmit` usar `SubmitEvent<HTMLFormElement>` (no `FormEvent`,
  deprecado en los tipos de React).
- Los wrappers de `invoke` viven en `src/lib/commands.ts` y tienen tipos generados
  o escritos a mano que reflejen los structs Rust. Ningún `invoke` fuera de ahí. Si
  el drift de tipos se vuelve costoso, evaluar generación con `specta`/`tauri-specta`
  sin romper la regla de un solo punto de invocación.
- Estado global con Zustand solo para lo no sensible (tema, idioma, perfil activo).
  Nada de datos clínicos en store global: se cargan por comando y se hidratan en
  componentes.
- Componentes sin lógica de negocio: reciben props, llaman comandos, muestran estado.
- Tailwind v4: usar el shorthand de variables CSS para el tema, p.ej.
  `text-(--color-muted)`, `bg-(--color-surface)`, `border-(--color-border)`,
  `text-(--color-danger)`, `bg-(--color-success-soft)`. El color principal es
  `--color-primary` (`bg-(--color-primary)`) con texto
  `text-(--color-primary-foreground)`; definido en `src/styles/index.css` junto
  con los overrides de `.dark`. No agregar colores hardcodeados nuevos
  (`text-slate-*`, `bg-green-50`, etc.): sumar/usar variables semánticas.
- Tema claro/oscuro en `src/lib/theme.ts` (Zustand + `localStorage`
  `miscontroles.theme`, agrega `.dark` a `<html>`); usar `ThemeToggle` en
  cabeceras/Vault. `color-scheme` se setea para inputs nativos.

**Naming:**
- Tablas y columnas SQLite en `snake_case`.
- Tipos Rust en `PascalCase`, módulos en `snake_case`.
- Comandos Tauri en `snake_case`; argumentos en `snake_case` en Rust y `camelCase`
  en JS (Tauri convierte argumentos automáticamente; los wrappers de `commands.ts`
  ocultan la diferencia).
- Códigos de dominio e i18n en inglés (`taken`, `omitted`, `late`); textos de UI
  traducidos con i18next usando `labelKey` en `es` y `en`.

## Patrones clave

**Agregar un comando Tauri:**
1. Definir el struct de entrada/salida en `crates/domain/src/` o en `src-tauri/src/commands/`.
2. Implementar la lógica en el crate correspondiente (`domain`, `db`, `export`, `sync`, `crypto`) con tests.
3. Escribir el comando delgado en `src-tauri/src/commands/<dominio>.rs` que solo
   recibe, valida con el dominio y llama al núcleo.
4. Registrar en `src-tauri/src/lib.rs`.
5. Escribir el wrapper tipado en `src/lib/commands.ts`.

**Agregar un tipo de evento:**
1. Sumar variante al enum `EventType` en `crates/domain/src/event.rs`.
2. Migración SQLite si cambia el esquema.
3. Renderizador en `export/` (Markdown y PDF/Typst).
4. Componente de UI en `src/features/events/`.
5. i18n en `locales/es.json` y `locales/en.json` (mantener paridad de claves).

**Agregar una variable de medición:**
1. Agregar la entrada a `CLINICAL_VARIABLES` en `src/config/variables.ts` con `id`,
   `labelKey`, `category`, `inputType`, `unit`, `icon` (lucide-react) y `validation`.
2. Si es una categoría nueva, sumarla a `CATEGORIES` en el mismo archivo.
3. Para `composite`, definir `subFields` con `key`, `labelKey`, `unit` y `validation`.
4. Agregar las claves de traducción a `locales/es.json` y `locales/en.json`.
5. No tocar formularios ni lógica de UI: los componentes genéricos ya renderizan
   `number`, `composite` y `range`.
6. Verificar que el renderizador de export agrupe/etiquete usando el snapshot del
   payload (sin hardcodear la variable en Rust).

## Lo que NO hay que hacer

- ❌ Poner `invoke` fuera de `src/lib/commands.ts`.
- ❌ Usar plugins de Tauri directamente desde JS (Keystore, share, notificaciones, filesystem).
- ❌ Guardar la DEK, la contraseña o la frase BIP-39 en `localStorage` o en cualquier
  archivo plano. Solo en memoria, envuelta en Keystore o en el envelope cifrado.
- ❌ Almacenar estudios, fotos o adjuntos binarios de cualquier tipo.
- ❌ Ofrecer recomendaciones clínicas ("su glucemia está peligrosa, ajuste la dosis").
  Mostrar valores y tendencias está bien; interpretar te acerca a software médico.
- ❌ Modelar turnos formales, roster, asignación de cuidador a franja. No en el MVP.
- ❌ Crear una app separada "paciente" y "cuidador". Es una app, con roles.
- ❌ Confiar en el frontend para autorización. El rol se hace cumplir en UI y en el
  relé, pero la barrera real es posesión de la DEK.
- ❌ Derivar `recorded_by` o el rol de la biometría/Keystore.
- ❌ Habilitar biometría global en una tablet compartida con
  `biometric_unlock = disabled/admin_only`.
- ❌ Agregar features antes de validar el loop de dos toques para registrar una toma.
- ❌ Hardcodear variables clínicas en componentes, comandos o export: van en
  `src/config/variables.ts`.
- ❌ Sumar otra librería de íconos: se usa `lucide-react` en toda la UI.

## Testing

- **Núcleo Rust:** unitarios por crate. Cripto con vectores de prueba. Sync con
  escenarios de conflicto simulados (incluyendo tombstones y LWW, Fase 4). Export
  con tests de paridad de locales, series de tendencia, SVG válido, Markdown
  (tablas/escaping/sin gráficos) y PDF ES/EN válido sin metadatos.
- **Comandos Tauri:** tests de integración con SQLite temporal cifrado con SQLCipher
  y `tempfile` (ver `src-tauri/src/commands/backup.rs` y `export.rs`):
  backup/restore formato 2 con miembros, restore de backup legado formato 1,
  migración de `vault.envelope.json` a `member_<id>.enc`, operaciones de miembros
  (crear, reset PIN, rol, revocar), rate limiting de PIN y exportación dual PDF +
  Markdown (rango, secciones, idioma; sólo Admin, rechazando Editor/Viewer).
- **Frontend:** Vitest + Testing Library (`pnpm test`, tests en `src/**/*.test.tsx`),
  typecheck explícito con `pnpm typecheck` (`tsc --noEmit`) y build con `pnpm build`.
  mockeando `@tauri-apps/api/core` con `invoke`. Cubrir flujos críticos: registrar
  toma en dos toques, omitir con motivo, guardar medición y ánimo rápido, exportar y
  compartir PDF/Markdown, crear vault/desbloquear, miembros y paridad i18n ES/EN. No
  hace falta cobertura alta; sí cubrir el loop de adherencia y los flujos críticos.
- **Android:** validar en dispositivo real, no solo emulador. Especialmente Keystore,
  notificaciones y share sheet.

## Release notes y tags

- **Obligatorio:** cada tag `v*` debe tener `docs/releases/<tag>.md` creado a
  partir de `docs/releases/TEMPLATE.md`, con todas las secciones completas.
- **Siempre la misma estructura:** estado (prerelease/release), novedades,
  requisitos e instalación (Android/Linux/Windows), verificación de
  `SHA256SUMS.txt`, advertencias, reportar problemas y licencia. No omitir
  secciones ni dejarlas vacías.
- Dejar `{{TAG}}`, `{{SHA}}` y `{{ESTADO}}`: el workflow `release.yml` los
  reemplaza. Cualquier otro `{{...}}` debe completarse antes del tag.
- Commitear las notas **antes** de pushear el tag. El workflow falla si falta
  `docs/releases/<tag>.md` o si quedan placeholders `{{...}}`.
- El workflow primero corre el gate de tests (`pnpm typecheck`, `pnpm test`,
  `pnpm build`, `cargo test --workspace --locked`,
  `cargo check -p mis-controles --locked`);
  si falla, no se construyen ni publican los binarios. Después aplana los
  assets, genera `SHA256SUMS.txt` con nombres planos y crea/actualiza el GitHub
  Release (`--prerelease` si el tag tiene `-`; fuerza `--draft=false` al
  actualizar uno existente).
- **MSI de Windows:** WiX exige una versión numérica. Si la versión de
  `tauri.conf.json` tiene sufijo prerelease con texto (p. ej. `0.1.0-alpha.2`),
  mantener `bundle.windows.wix.version` con un valor numérico
  (`major.minor.patch[.build]`, p. ej. `0.1.0.2`).

## Al trabajar en una tarea

1. Leer este SKILL.md y el `docs/DESIGN.md` relevante.
2. Si la tarea toca cripto o sync, revisar la sección correspondiente de
   `docs/DESIGN.md` (crates, envelopes, outbox, resolución de conflictos) antes de
   inventar.
3. Escribir tests primero en el núcleo si es lógica de dominio.
4. No agregar dependencias sin justificar (especialmente en el APK Android, donde
   cada MB cuenta).
5. Si la tarea cambia el modelo de datos o el formato de export, actualizar
   `docs/DESIGN.md`; si cambia el stack, actualizar `docs/README.md` también.
6. Si la tarea cambia flujos visibles para el usuario (roles, navegación,
   medicación, export, backups), actualizar `docs/GUIAUSUARIO.md`.
7. Toda la documentación se edita en `docs/`, nunca en la raíz (excepto `LICENSE`
   y archivos estándar del repo).
