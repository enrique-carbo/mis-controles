# ADR-0003 — Eventos inmutables, pautas de medicación y variables configurables

- **Estado:** aceptado (implementado en `mc-domain`).
- **Fecha:** 2026-12.

## Contexto

Un paciente crónico tiene medicación con pautas que no son siempre “todos los
días a la misma hora”: días alternos, días específicos con dosis distintas
(p. ej. Acenocumarol 1 mg / 2 mg por día), tratamientos temporales (antibióticos
por 10 días) y variables clínicas que crecen con el tiempo. Además la historia
debe ser auditable y no reescribirse al corregir errores.

## Decisión

- **Log append-only de eventos:** `Event` con `id` UUIDv7, `profile_id`,
  `event_type` (`medication_dose`, `measurement`, `note`, `correction`),
  `scheduled_at`, `administered_at`, `status`, `recorded_by`, `created_at`,
  `corrects_event_id` y `payload` JSON cifrado con `version`.
- **Tomas derivadas, no persistidas:** las dosis esperadas se calculan desde la
  pauta del medicamento; al registrar/omitir se emite un evento.
- **Estados de toma:** `taken`, `omitted`, `late` (tarde si supera
  `scheduled_at + tolerancia`, default 60 min). No existe “desmarcar”: se
  corrige con un evento `correction` que referencia al original.
- **Pauta tipada `MedicationSchedule`:**
  - `Daily { times }`
  - `Weekly { days }` (0 = lunes … 6 = domingo; horario y dosis override por día)
  - `EveryNDays { every_days, times }` anclado a `start_date`
  - `start_date`/`end_date` definen vigencia; si hay `end_date` el tratamiento
    es temporal. Cada toma resuelve su dosis esperada (override o dosis base) y
    se guarda snapshot en el evento.
- **Zona horaria y DST:** la pauta se interpreta en la zona IANA del perfil; una
  hora inexistente por DST se omite y una ambigua toma la primera ocurrencia.
- **Variables clínicas:** catálogo declarativo en `src/config/variables.ts`
  (`number | composite | range`, validación, ícono Lucide, `labelKey`). Rust no
  conoce variables de antemano: persiste valores + snapshot de metadata
  (`labelKey`, `label`, unidad, componentes) y valida invariantes/range.

## Consecuencias

- Positivas: historial auditable, adherencia correcta para pautas especiales,
  agregar variables clínicas no requiere tocar Rust ni UI genérica, corregir no
  destruye evidencia.
- Negativas: las dosis vencidas no registradas son “pendientes” derivadas (no
  se crean eventos fantasma); cambios de pauta pueden afectar la derivación de
  días pasados sin evento (limitación conocida; los eventos registrados tienen
  snapshot de dosis).
- El payload versionado permite evolucionar formato sin romper eventos viejos.

## Alternativas descartadas

- Guardar cada dosis esperada como evento al crear la medicación: genera ruido y
  complica cambios de pauta.
- Editar/borrar eventos para corregir: rompe auditoría e inmutabilidad.
- Catálogo de variables hardcodeado en Rust: obligaría a tocar backend por cada
  métrica nueva.
