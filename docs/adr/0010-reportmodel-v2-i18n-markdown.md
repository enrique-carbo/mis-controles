# ADR-0010 — ReportModel v2, i18n compartido, Markdown y export dual

- **Estado:** aceptado (Etapas 1–4 implementadas; Etapa 5 de validación en
  dispositivo pendiente).
- **Fecha:** 2026-12.

## Contexto

La Fase 3 pide PDF y Markdown, selector de secciones, traducción completa ES/EN
(UI e informe) e idioma del informe independiente del idioma de la UI. El
`ReportModel` v1 llevaba textos ya resueltos en español y fechas preformateadas,
y el único comando exportaba PDF. Hacía falta un modelo semántico y un catálogo
de traducciones único para evitar que UI y Rust se desincronicen.

## Decisión

- **Catálogo compartido:** `locales/es.json` y `locales/en.json` son la única
  fuente de textos. El frontend los consume con i18next; `mc-export` los incluye
  con `include_str!` y los aplana a claves `a.b.c`. Un test de paridad de claves
  ES/EN corre tanto en Vitest como en Rust. Si falta una clave se cae al
  español y, para labels clínicos, al label del snapshot guardado en el evento.
- **`ReportModel` v2 semántico:** `language`, fechas ISO (`YYYY-MM-DD` y hora
  local `YYYY-MM-DDTHH:MM`), sexo como enum, pauta como `MedicationSchedule`,
  estados como enum y mediciones con `variable_id` + `label_key` + snapshot de
  fallback, valores numéricos, componentes y rango de validación (para ejes de
  variables de rango). Los renderizadores traducen labels, pautas, estados y
  fechas.
- **Dos renderizadores sobre el mismo modelo:**
  - `render_pdf`: Typst embebido, `lang` según idioma del informe, escaping
    Typst de todo texto libre, `creator` vacío y sin timestamp. Incluye
    gráficos de tendencia vectoriales (SVG generado en Rust y embebido en Typst)
    sin librerías externas de gráficos.
  - `render_markdown`: listas, resúmenes y tablas numéricas, sin imágenes ni
    gráficos, escaping de Markdown (`\ # * _ [ ] | ` > ~ <` y saltos de línea).
- **Tendencias (`trends`):** `build_trend_series` agrupa mediciones por variable
  o por componente (presión: sistólica/diastólica), ordena cronológicamente y
  calcula mín/máx/último/promedio; variables de rango conservan su eje de
  validación (p. ej. dolor 1–10). Se limitan a 10 series y 24 puntos por serie
  (downsampling preservando extremos). En PDF cada serie con ≥2 puntos se dibuja
  como SVG (ejes, línea, puntos, estadísticas, etiquetas escapadas XML) y las de
  1 punto se muestran como valor; sin bandas clínicas ni recomendaciones. En
  Markdown se exportan tablas y resúmenes, nunca gráficos. La sección es
  activable/desactivable con el resto de secciones.
- **Comando dual `export_report`:** recibe `from`, `to`, `sections` y
  `language` (`es | en`); genera `.pdf` y `.md` en la misma operación en
  Descargas (o `exports/` como fallback) con nombre
  `informe-miscontroles-<from>-a-<to>.<ext>` y devuelve ambas rutas, nombres y
  tamaños. Todos los roles activos (`admin`, `editor`, `viewer`) pueden
  exportar; un miembro revocado no.
- **Compartir:** `share_report_file` recibe `path`, `mimeType` y `title`
  opcional; en Android usa `tauri-plugin-sharekit` con
  `application/pdf` o `text/markdown`. La UI mantiene el aviso de que ambos
  archivos viajan sin cifrar.
- **UI `ExportReport`:** selector de idioma del informe (default = idioma de la
  UI, editable independientemente), checkboxes de secciones, botón “Generar PDF y
  Markdown” y resultado con ambos archivos y botones de compartir.

## Consecuencias

- Positivas: informe en inglés desde UI en español; un solo comando y un solo
  modelo para ambos formatos; tests de paridad evitan drift de traducciones;
  Markdown liviano para mail/WhatsApp y PDF para imprimir.
- Negativas: `mc-export` depende de `serde_json` para leer locales; los textos
  traducidos se resuelven en tiempo de render y cualquier clave nueva debe
  agregarse a ambos idiomas. El generador de SVG es propio y acotado: si se
  necesitan muchos tipos de gráfico habrá que mantenerlo y testearlo.
- Los archivos exportados siguen siendo texto plano sin cifrar: la amenaza y el
  aviso de UI no cambian respecto de ADR-0005.
