# MisControles — Roadmap

Fases con criterio de salida. No se avanza a la fase siguiente sin cumplir el
criterio de la anterior.

## Fase 0 — Diseño

Docs base en `docs/`: README, DESIGN, SKILL y ROADMAP. Las decisiones de stack y
cripto están cerradas en DESIGN (SQLCipher + `sqlx`, Typst embebido, DEK/KEK con
Keystore y recuperación BIP-39).

Estado de documentación: `SECURITY.md` y los ADRs 0001–0010 están redactados en
`docs/` y reflejan las decisiones implementadas y validadas. La licencia del
proyecto es `AGPL-3.0-or-later` (`LICENSE` en la raíz). Queda pendiente
`AGENTS.md` (opcional, puede apuntar a `SKILL.md`).

**Salida:** ✅ los documentos base, `SECURITY.md` y los ADRs están escritos y
revisados; las decisiones de stack y cripto están cerradas.

## Fase 1 — Vertical slice Android

Un perfil, un miembro `admin`, medicación con pauta horaria, registro de toma en dos
toques, mediciones (presión, glucemia, frecuencia cardíaca, peso/talla y oximetría)
con historial de variables vitales, export PDF (Typst embebido) compartido por share
sheet, DEK envuelta por Keystore (usada solo desde Rust) y recuperación BIP-39. Sin
estudios/fotos, sin sync, sin roles múltiples.

**Estado actual:** ✅ validado en dispositivo Android real (**TCL 408, Android 12**) —
Keystore/biometría, share sheet del PDF, SQLCipher, backup/restore `.zip`,
recuperación BIP-39 y PIN. CI verde en desktop y Android (APK debug como artifact).

**Salida:** un cuidador puede cargar un día completo y exportar un PDF que un médico
lee sin preguntar. Validado en dispositivo Android real, no en emulador.

Criterio medible del PDF: 1–2 páginas por defecto, secciones con jerarquía clara,
fuentes embebidas con acentos correctos, sin metadatos del dispositivo, advertencia
de que el PDF viaja sin cifrar antes de compartirlo.

## Fase 2 — Cuidadores y roles

Admin + editores en una tablet, PIN por miembro, envelopes múltiples, autoría visible
en cada evento y `device_policy.biometric_unlock` (`disabled | admin_only |
any_member`): en tablet compartida la biometría no reemplaza miembro + PIN.

**Estado actual:** implementado en código y CI — miembros con PIN/envelopes
propios (`member_<id>.enc`), roles `admin/editor/viewer` aplicados en UI y
comandos, `MembersPanel` para gestión, autoría por `member_id`, y
`device_policy.biometric_unlock` (`disabled | admin_only | any_member`) con flujo
miembro + PIN en `any_member`. Backups formato 2 incluyen todos los envelopes;
formato 1 sigue siendo restaurable.

Validado completo en dispositivo real (**TCL 408, Android 12**) con el APK
release firmado con keystore propia: restauración desde backup, ingreso con
Admin/Editor/Viewer, relevo entre editores con autoría visible, revocación de
miembro (el revocado ya no puede desbloquear el vault), flujo biométrico
`any_member` (huella + miembro + PIN) y política `device_policy.biometric_unlock`.
Implementados además: revisiones de pauta (`medication_revisions`, integridad
del historial de dosis esperadas) y rate limiting de PIN con backoff persistido.

La rotación de DEK al revocar queda diferida fuera del MVP (ver `SECURITY.md`).

**Decisión (MVP):** la rotación de DEK al revocar un miembro queda **diferida
fuera del MVP** por costo/complejidad (recifrado completo, re-envoltura de PINs
de otros miembros, nueva frase BIP-39 y reset del Keystore). Revocar borra el
envelope e impide el ingreso; mitigaciones operativas y límites en `SECURITY.md`.

**Salida:** dos cuidadores se relevan sin pisarse; el registro muestra quién hizo qué.

## Fase 3 — Export completo

Markdown + PDF, selector de secciones, idioma del informe independiente de la UI,
variables clínicas adicionales configurables (p.ej. IMC, dolor), gráficos de
tendencia.

**Salida:** el PDF es "el producto real"; un médico de cabecera lo recibe y lo usa.

**Estado:** ✅ **validado en dispositivo real** (**TCL 408, Android 12**) con el
APK release `v0.1.0-alpha.3`. Etapas 1–5 completas — i18n completo ES/EN de UI e
informe, nuevas variables clínicas + ánimo rápido diario, notas clínicas, tema
oscuro, navegación con drawer, `ReportModel` v2 con exportación dual PDF +
Markdown (solo Admin), gráficos de tendencia vectoriales solo en PDF (SVG
propio, sin librerías externas; altura constante excluida; Markdown con
tablas), Historial con detalle por día y estado derivado **Sin registro** a las
24 h. Además se agregó la guía de usuario y el gate de tests en el workflow de
release.

## Fase 4 — Sync automático

Outbox + relé ciego + LWW/append-only, tombstones, versionado de esquema entre
clientes, familia remota como viewer, enrolamiento de dispositivos por código.

**Salida:** dos dispositivos convergen sin conflictos visibles; la familia remota ve
los datos sin que el servidor pueda descifrarlos.

## Fase 5 — Institución

Tablet por paciente, auto-lock y política de dispositivo compartido, wipe/re-provisión
al alta, enrolamiento por código, flujo de baja con export `.zip`.

**Salida:** una residencia puede operar sin mezclar datos entre pacientes; la familia
conserva la propiedad de los datos.

## Fuera de alcance

### Definitivo

- **Estudios, fotos o cualquier adjunto binario.** No se almacenan ni se exportan.

### Por ahora

- eMAR institucional con auditoría regulatoria.
- Integración con sistemas clínicos (FHIR, HL7).
- Recomendaciones clínicas o ajuste de dosis.
- Flota de tablets con gestión centralizada.
- Turnos formales con roster y responsable asignado.
