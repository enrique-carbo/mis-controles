# MisControles

Historia clínica personal y gestor de medicación crónica para pacientes y sus cuidadores.
Local-first, cifrado en reposo, exportable para compartir con tu médico.

> **Estado:** pre-alpha (diseño). No hay código de producción todavía.

## El problema

Un paciente crónico maneja varias drogas, mediciones (presión, glucemia, oximetría,
peso/IMC), visitas y notas clínicas. Hoy eso vive en papel, en notas del teléfono y
en fotos de WhatsApp. Cuando llega la consulta, el médico recibe un montón de datos
sin orden o no recibe nada.

Del otro lado, el cuidador (hijo/a, pareja, cuidador contratado) lleva la medicación
de memoria, anota en papel y coordina con el resto de la familia por mensajería.

## Qué hace

### MVP (Fase 1)

- **Un perfil de paciente** con medicación crónica de pauta horaria.
- **Registro de tomas en dos toques**, con estado (`taken`, `omitted`, `late`) y
  autoría.
- **Mediciones:** presión arterial, glucemia, frecuencia cardíaca, peso/talla,
  circunferencia de cintura y oximetría, con historial de variables vitales, IMC e
  índice cintura-altura (ICA) en el inicio.
- **Export PDF** selectivo, pensado para leerse en 30 segundos en la consulta.
- **Cifrado en reposo** con DEK envuelta por el Android Keystore y recuperación
  BIP-39 del Admin.
- **Mobile-first:** pensado para usarse en el teléfono o en una tablet compartida.

### Visión completa (fases posteriores)

- **Perfiles de paciente** en un mismo vault (vos, tu madre, tu padre).
- **Variables clínicas adicionales configurables** (p.ej. IMC, dolor): se agregan
  editando un solo archivo (`src/config/variables.ts`), sin tocar la UI.
- **Export para el médico** en PDF o Markdown, **selectivo por secciones**, con
  idioma de informe independiente de la UI.
- **Roles**: un Admin configura, editores registran, viewers miran.
- **Sync automático** entre dispositivos vía outbox + relé ciego.
- **Privacidad real**: todo se cifra en reposo. Los datos no salen del dispositivo
  salvo que vos los exportes.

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
- **Rust** (núcleo sin Tauri: cripto, SQLite cifrado, sync, export)
- **SQLite cifrado: SQLCipher con `sqlx`** (decisión cerrada, ver DESIGN.md)
- **Crates cripto:** `aes-gcm`, `argon2`, `bip39`, `zeroize`, `sha2`
- **PDF: Typst embebido** desde Rust (decisión cerrada, ver DESIGN.md)
- **i18next** para i18n (`es` en MVP; `en` en Fase 3), `lucide-react` para íconos,
  tema claro en MVP con CSS variables preparadas para oscuro (Fase 3)

Los plugins de Tauri (Keystore, share sheet, notificaciones) se usan **solo detrás de
comandos Rust**; el frontend nunca los invoca directamente. En Android:
`tauri-plugin-keystore` para desbloqueo rápido con huella/rostro (la DEK queda
envuelta por Android Keystore, con PIN y frase BIP-39 como fallback) y
`tauri-plugin-sharekit` para compartir el PDF por el share sheet nativo. La
biometría desbloquea el dispositivo, **no identifica al miembro ni da autoría**:
en tablet compartida se usa miembro + PIN según `device_policy` (ver DESIGN.md).

## Arquitectura en una imagen

```
UI (React, mobile-first)
        │  invoke (IPC)
Tauri commands (Rust, delgados)
        │
Núcleo Rust (workspace de crates sin Tauri)
  - crates/crypto  (AEAD, KDF, envelopes, BIP-39)
  - crates/domain  (entidades y reglas)
  - crates/db      (SQLCipher + sqlx, migraciones, repositorios)
  - crates/sync    (outbox, relé ciego; Fase 4)
  - crates/export  (ReportModel → PDF/MD con Typst)
```

Regla dura: **el frontend nunca toca el sistema operativo ni la base de datos**.
Solo invoca comandos. La flecha de dependencias apunta hacia el núcleo.

Detalle completo en [DESIGN.md](./DESIGN.md).

## Cómo correrlo

```bash
pnpm install
pnpm tauri dev          # desktop
pnpm tauri android init # una vez, genera src-tauri/gen/android (requiere JDK 17, SDK, NDK 27)
pnpm tauri android dev  # Android
```

Requisitos de Android: JDK 17 o 21, Android SDK con Build-Tools y API 36,
NDK r27, `ANDROID_HOME` y `NDK_HOME` configurados. El plugin de Keystore requiere
**Android 9+ (minSdk 28)** en el proyecto Android generado.

**Layouts:** mobile-first por defecto (`max-w-md`, bottom nav de 6 tabs) para
teléfono/tablet; desde `lg` (≥1024px, desktop) se muestra sidebar de navegación,
contenido más ancho (`max-w-5xl`) y grillas de dos columnas (Hoy, Informe,
Historial, listas). Misma app, sin forks por plataforma.

**CI (GitHub Actions):** `.github/workflows/ci.yml` no corre en cada commit; se
dispara manualmente (Actions → CI → **Run workflow**) o al pushear un tag `v*`:
- Desktop: `pnpm test`, `pnpm build`, tests Rust, `cargo check` y build Tauri debug.
- Android: instala SDK/NDK, inicializa el proyecto (`tauri android init`),
  regenera los iconos dentro de `gen/android/app/src/main/res` con
  `pnpm tauri icon assets/icon-manifest.json` (si se corren antes del `init`, el
  APK usa el icono por defecto de Tauri) y compila:
  - `miscontroles-android-debug-apk` (debug, pesado, para desarrollo).
  - `miscontroles-android-release-apk` (release arm64, firmado en CI).
- **Desktop builds (`.github/workflows/desktop.yml`):** mismo disparador manual
  o tag `v*`; compila y sube artifacts:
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
| Cuidadores y roles | 🟡 validado restore + Admin/Editor + revocación en TCL 408 (Android 12) con APK release firmado; falta relevo completo y `any_member` biométrico. Pautas versionadas y rate limiting de PIN implementados |
| Export completo | ⏳ |
| Sync automático | ⏳ |
| Institución | ⏳ |

Roadmap detallado en [ROADMAP.md](./ROADMAP.md).

## Documentación

Todo vive en `docs/`:

- [DESIGN.md](./DESIGN.md) — arquitectura, modelo de dominio y decisiones de diseño
- [SKILL.md](./SKILL.md) — convenciones para trabajar en el repo
- [ROADMAP.md](./ROADMAP.md) — fases y criterios de salida
- [SECURITY.md](./SECURITY.md) — modelo de amenazas, garantías y límites
- [docs/adr/](./adr/) — decisiones de arquitectura (ADR-0001 a ADR-0009)

Pendiente de redactar: `AGENTS.md`.

## Licencia

*(a definir)*
