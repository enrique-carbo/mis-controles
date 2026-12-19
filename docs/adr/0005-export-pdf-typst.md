# ADR-0005 — Export para el médico: ReportModel + Typst embebido

- **Estado:** aceptado; superado parcialmente por ADR-0010 (`export_report` dual
  PDF+Markdown, `share_report_file` y ReportModel v2 localizado).
- **Fecha:** 2026-12.

## Contexto

El médico no es usuario de la app: recibe un informe para leer en pocos
segundos. Necesitamos un PDF corto, legible, con acentos correctos, sin
dependencias de servicios online, generado localmente en Rust y con secciones
seleccionables. Las opciones eran Typst embebido o `printpdf`.

## Decisión

- **Un `ReportModel` tipado** en `mc-export` con: perfil (sexo/fecha de
  nacimiento), período, secciones, medicación con resumen de pauta, tomas con
  adherencia y dosis esperada, mediciones y notas; incluye “Registrado por”.
- **Renderizador PDF con Typst embebido** (`typst`, `typst-layout`,
  `typst-pdf`), fuente **Liberation Sans** incluida en `crates/export/assets/`
  (licencia incluida) para asegurar glifos españoles.
- **Seguridad del render:** todo texto libre se escapa antes de insertar en la
  plantilla Typst; el PDF se genera con `creator` vacío y sin timestamp de
  dispositivo.
- **Selección:** el usuario elige rango de fechas y secciones (medicación,
  tomas/adherencia, mediciones, notas); al menos una sección obligatoria.
- **Distribución:** en desktop se guarda en Descargas; en Android se comparte
  con el share sheet nativo vía comando Rust (`share_report_pdf`,
  `tauri-plugin-sharekit`). La UI advierte que el PDF viaja **sin cifrar**.
- `Markdown` queda planificado para Fase 3 con el mismo `ReportModel`.

## Consecuencias

- Positivas: layout profesional y control fino sin servidor; fuente embebida
  garantiza acentos; tests de generación y exclusión de datos sensibles de
  metadatos; el `ReportModel` desacopla datos de render.
- Negativas: Typst agrega peso y tiempo de compilación al binario/APK; la
  plantilla debe mantenerse y testearse ante cambios de secciones.
- El PDF es texto plano por definición: el control es la advertencia en UI y no
  incluirlo automáticamente en backups compartidos.

## Alternativas descartadas

- `printpdf`: más liviano pero layout manual y menor calidad visual para el
  objetivo “legible en 30 segundos”.
- Generar PDF en frontend: viola la regla de no lógica de negocio fuera de Rust
  y expondría datos clínicos al WebView.
- Servicio online de PDF: contradice local-first y privacidad.
