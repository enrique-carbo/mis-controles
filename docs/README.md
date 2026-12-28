# MisControles

Historia clínica personal y gestor de medicación crónica para pacientes y sus cuidadores.
Local-first, cifrado en reposo, exportable para compartir con tu médico.

> **Estado:** proyecto en desarrollo activo, usable en Android (validado en un
> TCL 408 con Android 12; builds desktop Linux/Windows en CI). Fases 1, 2 y 3
> implementadas y validadas en dispositivo real (TCL 408, Android 12; última
> versión estable `v0.1.1`). Fases 4 (sync) y 5 (institución) no implementadas.
> Ver [ROADMAP.md](./ROADMAP.md).

## El problema

Un paciente crónico maneja varias drogas, mediciones (presión, glucemia, oximetría,
temperatura, peso/IMC), visitas y notas clínicas. Hoy eso vive en papel, en notas
del teléfono y en fotos de WhatsApp. Cuando llega la consulta, el médico recibe un
montón de datos sin orden o no recibe nada.

Del otro lado, el cuidador (hijo/a, pareja, cuidador contratado) lleva la medicación
de memoria, anota en papel y coordina con el resto de la familia por mensajería.

## Qué hace

- **Vault local cifrado:** SQLCipher con una DEK aleatoria de 32 bytes; el PIN de
  cada miembro (Argon2id) y una frase de recuperación BIP-39 del Admin envuelven
  la DEK. La DEK nunca cruza el IPC.
- **Miembros y roles:** Admin, Editor y Lector con PIN y envelope propios
  (`member_<id>.enc`), autoría por miembro en cada evento, revocación y política
  biométrica de tablet compartida (`disabled | admin_only | any_member`). La
  biometría solo desbloquea el dispositivo; no reemplaza miembro + PIN. Solo un
  Admin puede administrar miembros/backups y generar informes PDF/Markdown.
- **Medicación crónica:** pautas diarias, semanales o cada N días, con dosis por
  toma, tratamiento temporal, color de etiqueta y revisiones versionadas
  (`medication_revisions`, con vigencia desde la fecha de edición).
- **Registro de tomas en dos toques:** confirmar toma, omitir con motivo,
  adherencia mensual y **detalle de adherencia por día** al seleccionar un día
  del calendario, con autoría visible. Las tomas se derivan de la pauta
  respetando zona horaria IANA y cambios de horario (DST).
- **Signos vitales y mediciones configurables:** presión arterial, frecuencia
  cardíaca, frecuencia respiratoria, temperatura, saturación de oxígeno, peso,
  talla, circunferencia de cintura, glucemia, dolor (1–10) y ánimo (1–5), con
  historial por mes/variable, IMC e índice cintura-altura (ICA) en el inicio y
  registro rápido de ánimo en un toque, una sola vez por día local: al
  completarlo desaparece de Inicio hasta el día siguiente y queda como medición
  `mood` en el historial/informe. La altura es constante (`constant: true`): no
  aparece en Registro Diario, se carga una vez desde Antropometría y se puede
  corregir con “Editar altura”; peso y cintura siguen siendo repetibles. La
  altura también queda fuera de las series de tendencia (no genera gráfico ni
  tabla de tendencia), aunque sí figura en la sección de mediciones.
- **i18n completo ES/EN:** toda la UI y el informe se traducen; selector de
  idioma persistido como preferencia no sensible (`miscontroles.language`).
- **Export para el médico:** PDF y Markdown generados en una sola operación,
  selectivos por secciones (medicación, tomas y adherencia, mediciones,
  tendencias y notas) y con **idioma de informe independiente de la UI**.
  - **PDF** con Typst embebido, sin metadatos del dispositivo y gráficos de
    tendencia vectoriales (SVG generado en Rust, sin librerías externas).
  - **Markdown** liviano con tablas y resúmenes numéricos, sin gráficos.
  - Ambos se pueden compartir por el share sheet de Android (`application/pdf`
    y `text/markdown`) y se guardan **sin cifrar** (la UI lo advierte).
- **Respaldo y recuperación:** backup `.zip` formato 2 con base cifrada,
  recuperación y envelopes de todos los miembros; restauración con PIN o frase,
  compatible con backups legados formato 1. Rate limiting de PIN persistido
  (5 fallos → backoff exponencial 30 s → 15 min).
- **Notas clínicas:** pantalla propia en la navegación para que Admin/Editor
  registren observaciones con fecha y autoría; los Viewer solo consultan. Las
  notas se incluyen en la sección de notas del informe PDF/Markdown.
- **Tema claro/oscuro:** selector persistido como preferencia no sensible
  (`miscontroles.theme`); toda la UI usa variables CSS semánticas y respeta
  `color-scheme` en controles nativos.
- **Versión visible:** la app muestra su versión (de `package_info` de Tauri) en
  la pantalla de vault y en el header/sidebar una vez desbloqueada.
- **Android Keystore:** desbloqueo con huella/rostro con política de dispositivo;
  desactivar la biometría o cambiar de vault invalida la entrada anterior.
- **Mobile-first con desktop:** bottom nav de 5 accesos principales y menú
  hamburguesa (navigation drawer) con el resto de secciones: **Antropometría**,
  **Notas**, **Informe** y **Datos del paciente** (estas dos últimas solo Admin),
  además de idioma, tema, versión y bloqueo. Desde `lg` (≥1024 px) sidebar fija y
  grillas más anchas para revisar y exportar en desktop.

### Planificado

- **Fase 4 — sync automático:** outbox + relé ciego, resolución de conflictos,
  familia remota como viewer.
- **Fase 5 — institución:** tablet por paciente, auto-lock, wipe/re-provisión,
  enrolamiento y baja.
- Rotación de DEK al revocar un miembro (diferida fuera del MVP; ver
  `SECURITY.md`).

> **Fuera de alcance:** estudios, fotos y cualquier adjunto binario. Ver
> [ROADMAP.md](./ROADMAP.md#fuera-de-alcance).

## Para quién

- **Single-user:** una persona que gestiona sus propios controles.
- **Casa con cuidadores:** una tablet por paciente, varios cuidadores que registran
  lo que les toca en su horario, familia remota que mira.
- **Institución:** una tablet por paciente, cuidadores de la institución registran,
  la familia conserva la propiedad de los datos.

## Stack

- **Tauri v2** (Android, Windows, Linux)
- **React 19 + TypeScript strict + Tailwind v4 + Zustand**
- **Rust** (núcleo sin Tauri: cripto, SQLite cifrado, dominio, export, sync)
- **SQLite cifrado: SQLCipher con `sqlx`** (decisión cerrada, ver DESIGN.md)
- **Crates cripto:** `aes-gcm`, `argon2`, `bip39`, `zeroize`, `sha2`
- **PDF: Typst embebido** desde Rust; gráficos de tendencia en SVG propio
- **i18next** para i18n ES/EN, `lucide-react` para íconos
- **Tests:** Vitest + Testing Library en el frontend; unitarios e integración en
  Rust (`cargo test --workspace`)

Los plugins de Tauri (Keystore, share sheet, notificaciones) se usan **solo detrás de
comandos Rust**; el frontend nunca los invoca directamente. En Android:
`tauri-plugin-keystore` para desbloqueo rápido con huella/rostro (la DEK queda
envuelta por Android Keystore, con PIN y frase BIP-39 como fallback) y
`tauri-plugin-sharekit` para compartir PDF/Markdown por el share sheet nativo. La
biometría desbloquea el dispositivo, **no identifica al miembro ni da autoría**:
en tablet compartida se usa miembro + PIN según `device_policy` (ver DESIGN.md).

## Arquitectura en una imagen

```
UI (React, mobile-first, i18n ES/EN)
        │  invoke (IPC, solo vía src/lib/commands.ts)
Tauri commands (Rust, delgados)
        │
Núcleo Rust (workspace de crates sin Tauri)
  - crates/crypto  (AEAD, KDF, envelopes, BIP-39)
  - crates/domain  (entidades y reglas)
  - crates/db      (SQLCipher + sqlx, migraciones, repositorios)
  - crates/sync    (outbox, relé ciego; Fase 4)
  - crates/export  (ReportModel → PDF Typst + Markdown + SVG)
```

Regla dura: **el frontend nunca toca el sistema operativo ni la base de datos**.
Solo invoca comandos. La flecha de dependencias apunta hacia el núcleo.

Detalle completo en [DESIGN.md](./DESIGN.md).

## Cómo correrlo

```bash
pnpm install
pnpm typecheck           # tsc --noEmit (typecheck explícito)
pnpm test                # Vitest + Testing Library
pnpm build               # tsc + vite build
cargo test --workspace   # tests Rust (cripto, dominio, db, export, comandos)
```

Desarrollo y builds Tauri:

```bash
pnpm tauri dev          # desktop
pnpm tauri android init # una vez, genera src-tauri/gen/android (requiere JDK 17, SDK, NDK 27)
pnpm tauri android dev  # Android
```

Requisitos de Android: JDK 17 o 21, Android SDK con Build-Tools y API 36,
NDK r27, `ANDROID_HOME` y `NDK_HOME` configurados. El plugin de Keystore requiere
**Android 9+ (minSdk 28)** en el proyecto Android generado.

**Layouts:** mobile-first por defecto (`max-w-md`): barra inferior con 5
accesos principales (Hoy, Medicamentos, Historial, Medición, Vitales) y
**navigation drawer** con menú hamburguesa para todas las secciones (incluidas
Notas e Informe), idioma, tema, versión y bloqueo. Desde `lg` (≥1024 px,
desktop) se muestra sidebar de navegación fija, contenido más ancho
(`max-w-5xl`) y grillas de dos columnas (Hoy, Informe, Historial, listas). Misma
app, sin forks por plataforma.

**CI (GitHub Actions):**
- **Prerelease/release (`.github/workflows/release.yml`):** se dispara al pushear
  un tag `v*`; primero corre un **gate de tests** (`pnpm typecheck`, `pnpm test`,
  `pnpm build`, `cargo test --workspace --locked` y
  `cargo check -p mis-controles --locked`) y
  solo si pasa compila en paralelo el APK release Android firmado, los bundles
  Linux (`.deb` + `.AppImage`) y los instaladores Windows (`.msi` + NSIS `.exe`),
  aplana los assets, genera `SHA256SUMS.txt` y crea/actualiza el **GitHub
  Release** (marcado como prerelease si el tag contiene `-`) con todos los assets.

**Release notes (obligatorio, siempre con la misma estructura):** antes de
pushear un tag `v*`, crear `docs/releases/<tag>.md` copiando
[`docs/releases/TEMPLATE.md`](./releases/TEMPLATE.md), completar todas las
secciones y commitearlo. El workflow reemplaza `{{TAG}}`, `{{SHA}}` y
`{{ESTADO}}`, y **falla** si falta el archivo o quedan placeholders `{{...}}`.
Ver el ejemplo publicado en
[`docs/releases/v0.1.0-alpha.1.md`](./releases/v0.1.0-alpha.1.md).
- **CI (`.github/workflows/ci.yml`):** en cada push a `main`, en cada pull
  request y manualmente (Actions → CI → **Run workflow**) corre el job liviano de
  **tests** (`pnpm typecheck`, `pnpm test`, `pnpm build`,
  `cargo test --workspace --locked`, `cargo check -p mis-controles --locked`). Los jobs completos solo se disparan
  manualmente (`workflow_dispatch`), sin crear release:
  - Desktop: build Tauri debug.
  - Android: instala SDK/NDK, inicializa el proyecto (`tauri android init`),
    regenera los iconos dentro de `gen/android/app/src/main/res` con
    `pnpm tauri icon assets/icon-manifest.json` (si se corren antes del `init`, el
    APK usa el icono por defecto de Tauri) y compila:
    - `miscontroles-android-debug-apk` (debug, pesado, para desarrollo).
    - `miscontroles-android-release-apk` (release arm64, firmado en CI).
- **Desktop builds manual (`.github/workflows/desktop.yml`):** disparador manual;
  compila y sube artifacts:
  - Linux: `miscontroles-linux` (`.deb` + `.AppImage`).
  - Windows: `miscontroles-windows` (`.msi` + instalador NSIS `.exe`).
  - Ambos builds desktop verificados en CI con el layout responsive para
    pantallas grandes.

**Firma release Android:** si configurás los secrets `ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (opcional, default
`miscontroles`) y `ANDROID_KEY_PASSWORD` (opcional), el APK release se firma con
tu keystore propia. Si faltan, CI usa una keystore de prueba y emite un warning.
Generar la keystore una sola vez y **guardarla fuera del repo** (sin ella no se
pueden publicar actualizaciones):

```bash
keytool -genkeypair -v \
  -keystore miscontroles-release.keystore \
  -alias miscontroles -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 miscontroles-release.keystore > miscontroles-release.b64
# Cargar secrets en GitHub (Settings → Secrets and variables → Actions)
```

## Estado

| Fase | Estado |
|---|---|
| Diseño (docs base, modelo, cripto, stack cerrado) | ✅ cerrado |
| Vertical slice Android (perfil + medicación + toma + PDF) | ✅ validado en dispositivo real (TCL 408, Android 12) |
| Cuidadores y roles | ✅ validado en TCL 408 (Android 12) con APK release firmado: restore, Admin/Editor/Viewer, relevo, revocación y `any_member` biométrico. Pautas versionadas y rate limiting de PIN implementados |
| Export completo | ✅ validado en TCL 408 (Android 12) con APK `v0.1.0`: i18n ES/EN, variables nuevas + ánimo rápido, notas, tema oscuro, PDF+Markdown con idioma independiente y gráficos de tendencia solo en PDF, informes solo Admin, Historial con detalle diario y estado Sin registro (24 h) |
| Sync automático | ⏳ Fase 4 |
| Institución | ⏳ Fase 5 |

Roadmap detallado en [ROADMAP.md](./ROADMAP.md).

## Documentación

Toda la documentación vive en `docs/`:

- [DESIGN.md](./DESIGN.md) — arquitectura, modelo de dominio y decisiones de diseño
- [SKILL.md](./SKILL.md) — convenciones para trabajar en el repo
- [GUIAUSUARIO.md](./GUIAUSUARIO.md) — guía de uso de la app para pacientes y cuidadores
- [ROADMAP.md](./ROADMAP.md) — fases y criterios de salida
- [SECURITY.md](./SECURITY.md) — modelo de amenazas, garantías y límites
- [docs/adr/](./adr/) — decisiones de arquitectura (ADR-0001 a ADR-0010)
- [docs/releases/](./releases/) — plantilla y notas de cada release (`<tag>.md`)
- [AGENTS.md](./AGENTS.md) — punto de entrada para agentes (apunta a `SKILL.md`)
- [LICENSE](../LICENSE) — licencia del proyecto en la raíz del repo

El resumen del proyecto y la puerta de entrada al repo están en el
[README.md](../README.md) de la raíz.

## Licencia

MisControles se distribuye bajo la **GNU Affero General Public License v3.0 o
posterior** (`AGPL-3.0-or-later`). Ver el texto completo en
[`LICENSE`](../LICENSE).

En resumen: podés usar, estudiar, modificar y redistribuir la app libremente; si
distribuís una versión modificada (o la ofrecés como servicio en red) debés
publicar el código fuente bajo la misma licencia. El software se entrega **sin
garantía**.
