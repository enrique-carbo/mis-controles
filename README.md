# MisControles

Historia clínica personal y gestor de medicación crónica para pacientes y sus
cuidadores. **Local-first**, cifrada en el dispositivo y exportable en PDF o
Markdown para llevar al médico.

> **Estado:** `v0.1.1` usable en Android (validado en dispositivo real con
> Android 12) y builds de escritorio Linux/Windows. Las fases 1–3 están
> completas; sincronización (Fase 4) e institución (Fase 5) están planificadas.
> Ver [ROADMAP.md](docs/ROADMAP.md).

## Qué resuelve

Un paciente crónico maneja varias medicaciones, mediciones (presión, glucemia,
saturación, peso/IMC, etc.), visitas y notas. Hoy eso termina disperso en papel,
notas del teléfono y fotos de WhatsApp. MisControles ordena esa información en
un solo lugar privado y genera un informe claro para la consulta.

## Funcionalidades principales

- **Vault local cifrado:** SQLCipher + DEK que nunca cruza el IPC; PIN por
  miembro (Argon2id) y frase de recuperación BIP-39 del Admin.
- **Cuidadores y roles:** Admin, Editor y Lector con PIN propio, autoría visible
  en cada evento, revocación de miembros y política biométrica para tablet
  compartida.
- **Medicación crónica:** pautas diarias, semanales, cada N días o **única
  dosis** (vacunas), finalización inmediata, reactivación de crónicos, registro
  de tomas en dos toques con adherencia y tratamientos temporales de solo
  lectura al finalizar.
- **Mediciones y vitales:** presión, frecuencia cardíaca y respiratoria,
  temperatura, saturación, peso, talla, cintura, glucemia, dolor y ánimo, con
  calendario mensual de controles, detalle por día, IMC/ICA y gráficos de
  tendencia.
- **Notas clínicas e informe:** PDF (Typst embebido) y Markdown selectivos por
  secciones, en español o inglés, con idioma independiente de la interfaz.
- **Respaldo y recuperación:** backup `.zip` cifrado, restauración con PIN o
  frase, y bloqueo con rate limiting.
- **Actualizaciones:** chequeo manual contra GitHub Releases con aviso de versión
  nueva y enlace al release; sin segundo plano ni descarga automática.
- **Tema claro/oscuro e i18n ES/EN**, con diseño mobile-first y soporte desktop.

**Fuera de alcance:** estudios, fotos o cualquier adjunto binario; recomendaciones
clínicas o ajuste de dosis. MisControles **no es un dispositivo médico**.

## Instalación

Los paquetes publicados están en
[GitHub Releases](https://github.com/enrique-carbo/mis-controles/releases):

- **Android 9+ (arm64):** `MisControles-v<versión>-arm64-release.apk` (por
  ejemplo `MisControles-v0.1.2-arm64-release.apk`).
- **Linux x64:** `.deb` o `.AppImage`.
- **Windows 10/11 x64:** `.msi` o `.exe` (NSIS).

Pasos detallados de instalación y uso en la
[Guía de usuario](docs/GUIAUSUARIO.md).

## Desarrollo

Stack: **Tauri v2** + **React 19 / TypeScript strict / Tailwind v4 / Zustand** +
núcleo **Rust** en crates sin Tauri (`crypto`, `domain`, `db`, `sync`, `export`).

```bash
pnpm install
pnpm typecheck          # tsc --noEmit
pnpm test               # Vitest + Testing Library
pnpm build              # tsc + vite build
cargo test --workspace --locked
pnpm tauri dev          # app de escritorio
```

Más detalle de arquitectura, builds Android y CI en la
[documentación completa](docs/README.md).

## Documentación

- [Guía de usuario](docs/GUIAUSUARIO.md) — cómo usar la app paso a paso
- [Documentación completa](docs/README.md) — arquitectura, builds, CI y estado
- [Diseño](docs/DESIGN.md) — modelo de dominio y decisiones técnicas
- [Seguridad](docs/SECURITY.md) — modelo de amenazas, garantías y límites
- [Roadmap](docs/ROADMAP.md) — fases y criterios de salida
- [ADRs](docs/adr/) — decisiones de arquitectura (0001–0010)
- [Notas de release](docs/releases/) — cambios de cada versión
- [Guía para agentes](docs/SKILL.md) — convenciones del repositorio

## Licencia

Distribuido bajo **AGPL-3.0-or-later**. Ver [LICENSE](LICENSE).
