<!--
Plantilla obligatoria de release notes para MisControles.

Cómo usarla:
1. Copiar este archivo a `docs/releases/<tag>.md` (por ejemplo `v0.1.0.md`).
2. Completar TODAS las secciones y borrar los comentarios y placeholders `{{...}}`.
3. Dejar `{{TAG}}`, `{{SHA}}` y `{{ESTADO}}`: el workflow los reemplaza solo.
   `{{ESTADO}}` se resuelve a `⚠️ Prerelease` si el tag tiene guion (p. ej.
   `v0.1.0-alpha.1`) o a `Release` si es estable.
4. Commitear el archivo antes de pushear el tag `v*`.
5. No pushear el tag si falta el archivo o quedan placeholders: el workflow
   falla a propósito para que ningún release quede sin notas completas.

Estructura fija (mantener este orden y estos encabezados):
-->

## {{ESTADO}}

{{Resumen: qué es este release, estado general, avisos importantes para quien lo
instala y, si aplica, aclaración de que no reemplaza backups ni datos reales.}}

## Novedades

- {{Cambios y capacidades incluidos en este release, agrupados por tema.}}

## Requisitos e instalación

- **Android 9+ (API 28), arm64:** {{instrucciones del APK}}
- **Linux x64:** {{instrucciones de .deb / .AppImage y requisitos}}
- **Windows 10/11 x64:** {{instrucciones de .msi / .exe y avisos de firma}}

## Verificación

{{Cómo verificar los archivos con SHA256SUMS.txt en Linux/macOS y Windows.}}

## Advertencias

- {{Límites, funciones no implementadas y advertencias de seguridad/privacidad.}}

## Reportar problemas

Issues: https://github.com/enrique-carbo/mis-controles/issues

Código y licencia: GNU AGPL-3.0-or-later.
