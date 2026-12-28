# MisControles — Diseño

Documento vivo. Resume principios, dominio, arquitectura y las decisiones de stack
ya cerradas. Las decisiones individuales están en [`docs/adr/`](./adr/) y el modelo
de amenazas en [`SECURITY.md`](./SECURITY.md).

## Principios

1. **Local-first.** La app funciona sin red. La red es una conveniencia para
   sincronizar, nunca un requisito para leer o escribir datos.
2. **Privacy-first.** Los datos son del paciente. El servidor de sync es un tubo
   ciego: solo almacena blobs cifrados. Ni el operador del backend puede descifrar.
3. **Mobile-first.** El teléfono (y la tablet compartida) es el cliente principal.
   Desktop es secundario (revisar informes, exportar). El layout desktop se agrega
   con breakpoints, nunca al revés.
4. **El paciente es dueño, el médico es destinatario.** El médico no es usuario de
   la app; recibe un export. Esto simplifica el modelo (no hay multiusuario de
   consultorio) y enfoca el producto.
5. **Los eventos son inmutables.** Tomas, mediciones, notas: log append-only con
   autoría. Corregir = agregar un evento que referencia al original, no editar.
6. **El rol es advisory.** En local-first, quien tiene la DEK puede descifrar. La
   barrera real es posesión de la clave + confianza en el dispositivo. La UI y el
   relé hacen cumplir el rol; no prometemos más seguridad que esa.
7. **Accesibilidad.** Touch targets ≥ 44px, contraste AA, escalado de texto del
   sistema, etiquetas para lectores de pantalla y `env(safe-area-inset-*)`.

## Arquitectura en capas

```
┌─────────────────────────────────────────────┐
│ React 19 + TS + Tailwind v4 + Zustand       │  UI (WebView)
│ - componentes sin lógica de negocio         │
│ - invoke solo desde src/lib/commands.ts     │
└──────────────────┬──────────────────────────┘
                   │ IPC (invoke)
┌──────────────────▼──────────────────────────┐
│ Tauri commands (delgados)                    │  src-tauri/
│ - validación de entrada                      │
│ - llamada al núcleo                          │
│ - plugins (Keystore, share, notif.) en Rust  │
└──────────────────┬──────────────────────────┘
                   │
┌──────────────────▼──────────────────────────┐
│ Núcleo Rust (workspace sin Tauri)            │  crates/
│ - crypto/    AEAD, KDF, envelopes, BIP-39    │  mc-crypto
│ - domain/    Vault, Profile, Member, Event   │  mc-domain
│ - db/        SQLCipher + sqlx, repositorios  │  mc-db
│ - sync/      outbox, cliente relé, LWW       │  mc-sync (Fase 4)
│ - export/    ReportModel → MD/PDF (Typst)    │  mc-export
└──────────────────────────────────────────────┘
```

**Regla de dependencias:** ningún crate del núcleo depende de Tauri. `src-tauri`
depende de los crates que orquestan sus comandos delgados. `src/` (React) solo habla
por IPC a través de `src/lib/commands.ts`.

**Dependencias internas (DAG, sin ciclos):**

- `mc-crypto` y `mc-domain`: sin dependencias entre sí ni de otros crates internos
  (`mc-domain` es dominio puro).
- `mc-db` → `mc-domain` + `mc-crypto`.
- `mc-export` → `mc-domain`.
- `mc-sync` → `mc-db` + `mc-domain` + `mc-crypto` (se implementa en Fase 4).
- `src-tauri` → los crates que necesite según el comando.
- Si dos crates necesitan un tipo compartido, vive en `mc-domain`; si aparece un
  ciclo, se corrige moviendo el tipo, no creando una dependencia circular.

**Regla de plugins:** los plugins de Tauri que tocan el sistema operativo (Keystore,
share sheet, notificaciones, archivos) se usan exclusivamente desde Rust, envueltos
en comandos delgados. El frontend nunca accede a `localStorage` con secretos, al
filesystem, a la base de datos ni al Keystore directamente. En particular, el
Keystore se envuelve en un comando propio; no se expone un plugin que permita pedir
claves desde JavaScript.

**Almacenamiento:** la única base es SQLite cifrado con **SQLCipher + `sqlx`**,
accedido únicamente desde `crates/db` (nunca directo desde `src-tauri` ni JS). No se
usa `tauri-plugin-libsql` ni acceso a la DB desde JS.

## Modelo de dominio

```
Vault
 ├── admin_recovery.enc          DEK envuelta por BIP-39 del Admin
 ├── members: Member[]           admin | editor | viewer
 │    ├── member_id, role, revoked_at?
 │    └── envelope               DEK envuelta por PIN del miembro
 ├── profiles: Profile[]         pacientes
 │    ├── datos básicos, alergias, contacto de emergencia
 │    ├── medications[]          pauta horaria
 │    ├── events[]               append-only: dosis, mediciones, notas, correcciones
 │    └── export prefs
 └── device_policy               auto-lock, modo compartido
```

**Entidades:**

- **Vault:** unidad de cifrado. Contiene perfiles y miembros. Tiene una DEK única.
- **Profile:** paciente. Datos básicos (nombre, sexo opcional, fecha de nacimiento
  opcional, zona horaria) + medicación + eventos + preferencias de export.
- **Member:** persona con acceso. Rol (`admin` | `editor` | `viewer`), PIN, envelope
  propio de la DEK. Al revocarlo se borra su envelope y se marca `revoked_at`; el
  registro del miembro se conserva para poder resolver la autoría de eventos pasados.
  Siempre hay al menos un `admin` activo.
- **Medication:** nombre, dosis base, pauta tipada `MedicationSchedule`
  (`Daily`, `Weekly` por día de semana con dosis/horario por día, `EveryNDays`
  anclada a `start_date`, o `Single` con una única toma el día de `start_date`),
  zona horaria IANA del perfil, inicio/fin, `is_temporary` (tratamiento
  temporal de ciclo único), prescriptor, indicaciones, color de etiqueta
  opcional y ventana de tolerancia (default 60 min, configurable). Cada toma
  esperada incluye su dosis resuelta (override de la pauta o dosis base) y se
  guarda snapshot en el evento `medication_dose`. `mc-domain` deriva las tomas
  esperadas por día (respetando pauta, inicio/fin y DST) y clasifica cada toma
  como `taken` o `late`; no existe "desmarcar" una toma, se corrige con un
  evento. Las ediciones de pauta crean una `MedicationRevision` con
  `effective_from` (hoy al editar, `start_date` al crear); las fechas anteriores
  conservan su revisión (ver ADR-0009).
  - **Estados de medicamento:** *activo* (sin `finished_at`, no vencido si es
    temporal); *finalizado manualmente* (`finished_at` no nulo: desaparece de
    Hoy en el momento, pasa a Finalizados y conserva historial hasta el día de
    finalización inclusive); *temporal vencido* (`is_temporary` y
    `end_date < hoy`: Finalizados solo lectura). Un `Single` exige
    `is_temporary = true` y `end_date = start_date`.
  - **Reactivar:** solo para crónicos (`!is_temporary`) finalizados. Limpia
    `finished_at` y `end_date`, guarda una nueva revisión desde la fecha de
    reactivación y deja el hueco finalizado sin dosis esperadas.
  - **Eliminar:** borrado físico permitido únicamente desde el formulario de
    edición y si no existe ningún evento `medication_dose` asociado (error de
    carga); si hay historial, el backend lo rechaza con `has_history`.
- **MeasurementVariable:** definición declarativa de una métrica clínica (`id`,
  `labelKey`, `category`, `inputType`, `unit`, `icon`, `validation`, `subFields`).
  Las variables iniciales viven en `src/config/variables.ts`; ver "Variables
  clínicas configurables".
- **Event:** `id` (UUIDv7 generado en cliente), `type`, `profile_id`,
  `scheduled_at` (nullable), `administered_at` (nullable), `status` (nullable),
  `recorded_by` (member_id), `created_at`, `corrects_event_id` (nullable), `payload`
  (JSON cifrado con `version` de esquema del payload). Un cambio de forma en el
  payload incrementa `version`; la lectura mantiene compatibilidad con versiones
  anteriores.

**Tipos de evento (`EventType`):**

| Tipo | Cuándo se emite | Campos relevantes |
|---|---|---|
| `medication_dose` | Toma registrada u omitida | `scheduled_at`, `administered_at`, `status`, `medication_id`, `reason?` |
| `measurement` | Medición cargada | `variable_id`, `values`, `measured_at`, `context?`, `note?`, snapshot de metadata |
| `note` | Nota libre | texto en payload |
| `correction` | Corrige un evento anterior | `corrects_event_id`, motivo y evento corregido |

- **Estados de toma (`DoseStatus`):** `taken` | `omitted` | `late` (códigos estables
  en inglés; la UI y el informe los traducen con i18n). `late` se asigna al registrar
  una toma después de `scheduled_at + tolerancia`; `omitted` es una omisión explícita
  con motivo opcional.
- **Correcciones:** un evento `correction` referencia al original con
  `corrects_event_id` y lleva el detalle en payload. El original nunca se modifica ni
  se borra. Los renders y consultas resuelven la cadena y muestran el estado vigente.
- **`note`:** texto libre obligatorio (se recorta y no puede quedar vacío),
  creado desde la pantalla **Notas** (Admin/Editor), con autoría `recorded_by` y
  fecha del evento. Se lista en la UI y se exporta en la sección Notas del
  informe.
- **Dosis pendientes:** no se persisten como eventos. Se derivan de la pauta de la
  medicación para el rango consultado, en la zona horaria del perfil (manejando DST).
  Al actuar sobre una dosis (registrar u omitir) se emite el evento correspondiente.
  Si una dosis esperada sigue sin registro después de 24 h desde su hora pautada,
  pasa al estado derivado `unrecorded` (**Sin registro**) y deja de contarse como
  pendiente; la adherencia la sigue considerando no registrada.
- **Loop de dos toques:** (1) tocar la tarjeta de la dosis pendiente → se abre la hoja
  de confirmación con hora y estado pre-cargados; (2) confirmar. Omitir sigue el mismo
  flujo con selección de motivo. El registro se puede hacer aunque la hora pautada ya
  haya pasado.

## Variables clínicas configurables

Los desarrolladores agregan una métrica clínica nueva editando **un solo archivo
de definición**: `src/config/variables.ts`, más sus textos en `locales/es.json` y
`locales/en.json` (catálogo compartido entre la UI y el exportador Rust).
Sin tocar componentes, formularios ni lógica de UI.

```ts
// src/config/variables.ts
export const CATEGORIES = {
  vital_signs: { id: "vital_signs", labelKey: "categories.vital_signs", emoji: "🩺", /* ... */ },
  anthropometric: { id: "anthropometric", labelKey: "categories.anthropometric", emoji: "⚖️", /* ... */ },
  metabolic: { id: "metabolic", labelKey: "categories.metabolic", emoji: "🩸", /* ... */ },
  subjective: { id: "subjective", labelKey: "categories.subjective", emoji: "🧠", /* ... */ },
} as const;

export const CLINICAL_VARIABLES: VariableDefinition[] = [
  {
    id: "glucose",
    labelKey: "variables.glucose.label",
    category: "metabolic",
    inputType: "number",            // "number" | "composite" | "range"
    unit: "mg/dL",
    icon: Droplets,
    validation: { min: 20, max: 600, step: 1 },
  },
  {
    id: "blood_pressure",
    labelKey: "variables.blood_pressure.label",
    category: "vital_signs",
    inputType: "composite",
    icon: HeartPulse,
    subFields: [
      { key: "sys", labelKey: "variables.blood_pressure.sys", unit: "mmHg", validation: { min: 50, max: 250 } },
      { key: "dia", labelKey: "variables.blood_pressure.dia", unit: "mmHg", validation: { min: 30, max: 150 } },
    ],
  },
];
```

Incluye helpers (`getVariableById`, `getCategoryLabel`, `getUniqueCategories`) y
tipo `VariableDefinition` en `@/types`. Los textos visibles se resuelven con
i18next a partir de `labelKey` (`es` o `en`). El catálogo inicial incluye:
Signos vitales (presión arterial, frecuencia cardíaca, frecuencia respiratoria,
temperatura y saturación de oxígeno), Antropométricas (peso, talla, cintura),
Metabólicas (glucemia) y Subjetivas (dolor 1–10 y ánimo 1–5). El registro rápido
de ánimo en la pantalla de inicio crea una medición `mood` en un toque (solo
Admin/Editor), permite un solo registro por día local y después se oculta de
Inicio hasta el día siguiente; la medición queda en el historial y el informe.
La altura marca `constant: true` en `VariableDefinition`: no se ofrece en el
Registro Diario genérico y se carga/edita una sola vez desde Antropometría
(permitiendo corregir errores), mientras peso y cintura siguen siendo variables
repetibles. Nuevas variables se agregan a la config sin tocar UI ni Rust.
La pantalla de inicio calcula IMC (peso/altura²) e ICA (cintura/altura) y muestra
referencias orientativas de cintura según el sexo del perfil, sin emitir
recomendaciones clínicas.

**Reparto JS vs Rust:**

- **JS/TS (`src/config/variables.ts`):** es la fuente única de la definición y de
  la presentación (`labelKey`, categoría, emoji, ícono, `inputType`, unidad,
  validación de formulario). Los componentes de UI son genéricos y leen de acá.
- **Rust (`crates/domain` + `crates/db` + `crates/export`):** es un motor genérico de
  mediciones; no conoce ninguna variable de antemano ni tiene un catálogo duplicado.
  Persiste el evento con `variable_id`, `values` y un snapshot de metadata
  (`labelKey` + `label` resuelto + `unit`/componentes) que manda el frontend al
  registrar; valida invariantes (número finito, componentes requeridos, rango del
  snapshot) y exporta desde ese snapshot. Agregar una variable nueva **no requiere
  tocar Rust**.

- **Metadatos declarativos, no lógica en UI.** Los componentes de mediciones
  renderizan genéricamente según `inputType`: `number` (input numérico simple),
  `composite` (varios `subFields`, p.ej. presión `sys`/`dia`) y `range` (slider,
  p.ej. dolor 0–10). Ícono y categoría salen de la definición.
- **Persistencia genérica.** El payload del evento `measurement` (con su `version`)
  guarda `variable_id`, `values` por componente (`sys`, `dia`, o `value` para
  simples), `context` opcional y un snapshot de `labelKey`/`label`/`unit` para que
  el export en Rust no dependa de la versión del frontend ni de la traducción
  vigente.
- **Validación.** La UI aplica `validation` (min/max/step) desde la config; el
  comando Tauri valida invariantes genéricos (numérico, finito, componentes
  requeridos, rango del snapshot) antes de persistir.
- **Referencias y categorías.** `CATEGORIES` centraliza id, `labelKey`, emoji,
  `descriptionKey` y color; los helpers evitan mapear categorías a mano en cada
  pantalla.
- **Rust no conoce variables de antemano.** El núcleo persiste y exporta cualquier
  variable definida en la config sin cambios de código; el ReportModel y los
  renderizadores agrupan por categoría/orden usando el snapshot guardado.

**No existe entidad `Shift`.** La vista de "qué pasó en una franja" es una consulta
de eventos por `administered_at` + `recorded_by`. Si una institución pide turnos
formales, se agrega como capa de agrupación sin tocar el modelo de eventos.

## Criptografía

Modelo DEK/KEK con envelopes múltiples (uno por miembro):

- **DEK** (Data Encryption Key): AES-256-GCM, una por vault. Cifra todos los datos.
- **KEK** (Key Encryption Key): derivada con Argon2id + salt por miembro, a partir
  del PIN/contraseña. Un envelope por miembro. Parámetros base: 64 MiB de memoria,
  3 iteraciones, paralelismo 1 (ver ADR-0002). PIN mínimo de 6 dígitos con rate
  limiting persistido: 5 fallos → backoff exponencial 30 s…15 min (ver ADR-0009).
- **Recovery:** la DEK también se envuelve con Argon2id de una frase BIP-39 de 12
  palabras. La frase la tiene el Admin. Sirve para agregar miembros nuevos y para
  recuperar la tablet si se olvidan todos los PIN.
- **Keystore:** en Android, una clave del Android Keystore (accedida solo desde
  Rust) envuelve la DEK para desbloqueo rápido por biometría. No da autoría (la
  autoría la da el PIN del miembro que registra) ni identifica a la persona: la
  clave es del dispositivo. Uso diario con Keystore; recuperación con BIP-39. Si
  cambian las biometrías o se invalida la clave, el desbloqueo vuelve al
  PIN/envelope. En tablet compartida rige `device_policy.biometric_unlock` (ver
  "Biometría y autoría").
- **Cambiar contraseña:** solo se reescribe el envelope del miembro. No se recifra
  el vault.
- **Revocar miembro:** borrar su envelope y marcar `revoked_at`. Rotación de DEK
  como opción explícita del Admin (recifra todo, costoso).
- **AAD obligatorio** en cada operación AEAD, con contexto único y estable, por
  ejemplo `"event:<id>|profile:<profile_id>|vault:<vault_id>"`,
  `"envelope:member:<member_id>|vault:<vault_id>"` o
  `"export_prefs:<profile_id>|vault:<vault_id>"`. Nonce aleatorio por escritura.
- **Normalización** NFC antes de derivar; claves en memoria con
  `Zeroize` + `ZeroizeOnDrop`.

Implementación en `crates/crypto/`: `aes-gcm` para AEAD, `argon2` para
KDF, `bip39` para la frase de recuperación, `zeroize` para limpiar claves en memoria
y `sha2` para hashing.

## Sync

**Modo A (MVP): export/import `.zip` cifrado.** Sin servidor. Para respaldo y para
pasar del teléfono al escritorio. El `.zip` contiene la base cifrada y sus metadatos
de versión; se importa solo con la DEK/credenciales del vault.

**Modo B (Fase 4): outbox + relé ciego + LWW.**

- **Outbox `sync_queue`:** cada escritura encola en la misma transacción. El cambio
  y su evento salen juntos o no sale ninguno.
- **Relé ciego:** PocketBase o API propia que solo guarda blobs cifrados y metadatos
  de versión. El servidor nunca descifra. Metadatos mínimos: id opaco, versión,
  timestamp de servidor y tamaño; no se envía ningún dato clínico en claro.
- **Resolución:** unión de conjuntos para el log append-only (eventos); LWW con
  reloj de servidor para entidades mutables (perfil, medicamentos activos). Las
  entidades eliminadas usan **tombstones** para que el borrado se propague.
- **IDs:** UUIDv7 generados en cliente para evitar colisiones offline.
- **Migraciones/versión:** cada sobre incluye la versión de esquema; un cliente con
  esquema viejo no escribe sobre datos de uno nuevo hasta migrar.
- **Outbox:** se compacta/retira al confirmar el push y el estado local se recupera
  desde el relé o desde export `.zip` en un dispositivo nuevo.
- **Topologías:** el mismo motor sirve para un solo escritor (tablet por turnos) y
  para multi-escritor (dos cuidadores en sus teléfonos). El cliente no decide
  topología; el relé acepta pushes de miembros autorizados y el cliente resuelve
  con las mismas reglas siempre.

No hay sync de archivos ni adjuntos: fuera de alcance por diseño.

## Roles y topologías

**Roles:** `admin` (configura todo, custodia el recovery, gestiona
miembros/backups y es el único que puede generar y compartir informes PDF/Markdown),
`editor` (registra eventos), `viewer` (solo lectura). Siempre hay al menos un
`admin` activo. El `editor` no ve la sección Informe y el backend rechaza
`export_report` con `forbidden` para roles que no sean `admin`.

**El Admin configura:** vault, perfiles, miembros, enrolamiento de dispositivos,
política de auto-lock, agenda de medicación (desde la prescripción), plantillas de
export, rotación de DEK, backup/restore. El catálogo de variables clínicas es
código (`src/config/variables.ts`), no configuración de usuario.

**Topologías (mismo modelo, distinta cantidad de miembros y dispositivo):**

| Escenario | Perfiles | Miembros | Dispositivo | Admin |
|---|---|---|---|---|
| Solo paciente | 1 | 1 (`admin`) | Su teléfono | El paciente |
| Casa con cuidadores | 1 (o pocos) | 1 `admin` + N `editor` (+ `viewer` remoto) | Tablet por paciente | Familiar o paciente |
| Institución | 1 | 1 `admin` + cuidadores `editor` | Tablet por paciente | Familia (recomendado) o institución |

En institución, **Admin = familia** respeta "los datos son del paciente": si se va,
exporta el `.zip` cifrado y la tablet se borra y re-provisiona. Institución como
Admin es otro producto (eMAR institucional); no es el MVP.

**Enrolamiento:** el Admin genera un código (QR o corto) con la DEK envuelta para el
Keystore del dispositivo y los envelopes iniciales. La tablet lo escanea. Altas y
bajas posteriores no requieren presencia del Admin; solo el alta inicial y la
revocación fuerte.

**Dispositivo compartido:** `device_policy` define auto-lock, borrado tras intentos
fallidos y política de biometría. En Fase 5 se documenta el wipe/re-provisión al alta.

**Biometría y autoría (decisión de diseño):**

- Android Keystore **no identifica a la persona**: solo confirma que alguien
  autorizado del dispositivo se autenticó. Por eso la biometría sirve para
  **desbloquear el vault**, nunca para asignar `recorded_by` ni rol.
- La DEK de un vault en un dispositivo se guarda bajo una única clave del Keystore
  (`miscontroles.dek.v1`). No es una clave por miembro.
- `device_policy.biometric_unlock`: `disabled` | `admin_only` | `any_member`.
  - **Dispositivo personal / un solo Admin (Fase 1):** `any_member` habilitado;
    PIN y frase BIP-39 siguen como fallback.
  - **Tablet compartida (casa con cuidadores / institución):** `disabled` o
    `admin_only`. Cada cuidador se identifica con **miembro + PIN** (su envelope
    de la DEK) para registrar eventos con autoría confiable. La biometría del
    dispositivo no reemplaza ese paso.
  - **Teléfonos personales con sync (Fase 4):** cada dispositivo envuelve la DEK
    con su propio Keystore; cada cuidador usa la biometría de su teléfono.
- Si en una tablet compartida se habilita biometría, después de desbloquear la DEK
  la app debe pedir selección de miembro + PIN antes de registrar; la autoría surge
  siempre del `member_id` de la sesión, no de la biometría.
- `restore_backup` y cambios de vault invalidan la entrada del Keystore; el usuario
  debe volver a activar el acceso biométrico sobre el vault restaurado.

## Export para el médico

Implementado y validado en dispositivo (Fase 1 + Fase 3): PDF y Markdown
localizados desde el mismo `ReportModel` v2; ver ADR-0010.

**Un `ReportModel` único, dos renderizadores.**

```
Datos cifrados (SQLCipher)
        │
        ▼
ReportModel (Rust, struct tipado)
  - perfil, rango de fechas, secciones seleccionadas
  - condiciones, medicamentos, tomas, mediciones, notas
        │
   ┌────┴─────┐
   ▼          ▼
MdRenderer   PdfRenderer (Typst embebido)
(plantilla)  (plantilla)
   │          │
   ▼          ▼
 .md / texto   .pdf
```

- **PDF:** default para el médico. Generado en Rust con **Typst embebido**,
  `lang` según el idioma del informe y localizado con `locales/*.json`.
  Compartido por share sheet en Android vía `share_report_file`
  (`application/pdf`), "guardar como" en desktop. PDF sin cifrar por naturaleza:
  la UI advierte antes de compartir y el archivo se genera sin metadatos del
  dispositivo.
- **Markdown:** generado en la misma exportación, liviano y editable, con
  tablas/listas y sin gráficos embebidos. Se comparte como archivo
  `text/markdown` por share sheet o se abre como texto.
- **Selectivo:** el paciente elige perfil, rango de fechas y secciones
  (medicación, tomas/adherencia, mediciones, gráficos de tendencia, notas). No se
  exporta el vault entero.
- **Gráficos de tendencia (solo PDF):** series derivadas de las mediciones por
  variable/componente (presión: sistólica/diastólica), ordenadas y acotadas
  (máx. 10 series × 24 puntos por downsampling). Las variables constantes como
  altura/Talla se excluyen de tendencias (siguen en Mediciones). SVG generado en Rust sin
  librerías externas con ejes, línea, puntos, mín/máx/último/promedio y unidad;
  rango fijo por validación en dolor/ánimo; sin bandas clínicas ni
  recomendaciones. Markdown incluye la misma información como tablas y resumen
  numérico, nunca imágenes.
- **Idioma del informe** independiente del idioma de la UI (`es | en`), resuelto
  con catálogo compartido entre frontend y `mc-export`; fallback a español y al
  label guardado en el snapshot (ver ADR-0010).
- **Incluye "registrado por"** en mediciones y tomas (contexto para el médico).
- **Resolución de correcciones:** el ReportModel aplica las cadenas de corrección y
  muestra solo el estado vigente.
- **Escaping obligatorio** de todo texto libre antes de insertar en la plantilla
  (Markdown y Typst). Un `#` o `*` en una nota rompe el documento si no se escapa.
- **Aceptación del PDF MVP:** 1–2 páginas por defecto, legible y escaneable en 30
  segundos, secciones con jerarquía clara, fuentes embebidas con acentos y signos
  del español, sin metadatos. Los gráficos de tendencia son vectoriales, solo
  aparecen en PDF y se pagan si hay series con ≥2 puntos.
- **No FHIR/JSON** en el MVP. PDF y Markdown cubren al médico que imprime, lee o
  edita.

## Stack y herramientas

- **Tauri v2** — Android, Windows, Linux. Android estable desde 2024.
- **React 19 + TypeScript strict + Tailwind v4 + Zustand** — UI, con íconos
  `lucide-react` (única librería de íconos).
- **i18next** — i18n ES/EN completo de la UI y del informe (catálogo compartido
  en `locales/` con `mc-export`), con idioma de informe independiente.
- **Tema** — claro/oscuro con variables CSS semánticas (`--color-bg`,
  `--color-surface`, `--color-text`, `--color-muted`, `--color-border`,
  `--color-primary`, `--color-primary-foreground` y colores de estado); el
  selector global se persiste en `miscontroles.theme` y aplica `.dark` a `<html>`.
  `color-scheme` acompaña para inputs nativos.
- **Licencia** — GNU AGPL-3.0-or-later (ver `LICENSE`).
- **SQLite cifrado** — SQLCipher con `sqlx`, exclusivamente desde `crates/db`, con
  migraciones versionadas (`schema_migrations`) desde el día 1. `libsqlite3-sys` usa
  `bundled-sqlcipher-vendored-openssl` para compilar también en Android (OpenSSL
  vendorizado con el NDK, sin depender de librerías del host).
- **Crates cripto** — `aes-gcm`, `argon2`, `bip39`, `zeroize`, `sha2`.
- **Crates de dominio/utilidades** — `serde`, `serde_json`, `thiserror`, `uuid`
  (v7), `chrono` + `chrono-tz` para zona horaria IANA.
- **Íconos UI** — `lucide-react`.
- **Export PDF y Markdown** — Typst embebido desde Rust; Markdown con tablas y
  resúmenes; gráficos de tendencia en SVG propio solo en PDF.
- **Keystore Android** — `tauri-plugin-keystore`, accedido solo desde Rust
  (comandos propios `enable_biometric_unlock`, `disable_biometric_unlock`,
  `unlock_vault_with_keystore`). Requiere Android 9+ (minSdk 28).
- **Share sheet Android** — `tauri-plugin-sharekit`, invocado solo desde el comando
  Rust `share_report_file` (PDF o Markdown con `mimeType`); el archivo se copia al cache de la app y se comparte vía
  FileProvider.

## Riesgos conocidos

- **Retención.** El paciente no abre la app; el cuidador sí, pero apurado. El loop
  de dos toques para registrar una toma es más crítico que cualquier decisión de
  arquitectura.
- **Distribución.** Asociaciones de pacientes, médicos de cabecera, geriatras,
  obras sociales, residencias. Empezar a pensarlo en paralelo al MVP.
- **Adopción del médico.** El PDF tiene que ser corto, escaneable en 30 segundos y
  visualmente serio. Si parece volcado de datos, no se lee.
- **Deslizarse a software médico.** Mostrar valores y tendencias con rangos de
  referencia está bien; interpretar y recomendar cambia el marco regulatorio.
- **Marco legal.** Datos de salud personales (p.ej. Ley 25.326 en Argentina) y datos
  de terceros en perfiles familiares. La app no es dispositivo médico; corresponde
  disclaimers claros y política de privacidad.
- **Sobre-ingeniería.** El MVP debe ser brutalmente chico: un perfil, medicación,
  toma en dos toques, una medición, PDF, Keystore. Roles completos son Fase 2 y
  sync automático es Fase 4.
