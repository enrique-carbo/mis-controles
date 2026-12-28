# Guía de usuario — MisControles

Guía práctica para usar MisControles: historia clínica personal y gestor de
medicación crónica, local-first y cifrado en el dispositivo.

> Aplica a la versión `0.1.0` o posterior. Los nombres de botones se
> muestran en español; la interfaz también está disponible en inglés.

## Índice

1. [Qué es MisControles](#qué-es-miscontroles)
2. [Instalación](#instalación)
3. [Primeros pasos: crear el vault y el Admin](#primeros-pasos-crear-el-vault-y-el-admin)
4. [Miembros y roles](#miembros-y-roles)
5. [Navegación de la app](#navegación-de-la-app)
6. [Hoy](#hoy)
7. [Medicamentos](#medicamentos)
8. [Estados de las dosis y adherencia](#estados-de-las-dosis-y-adherencia)
9. [Historial](#historial)
10. [Registro Diario / Medición](#registro-diario--medición)
11. [Vitales](#vitales)
12. [Antropometría](#antropometría)
13. [Notas clínicas](#notas-clínicas)
14. [Datos del paciente](#datos-del-paciente)
15. [Informe para el médico](#informe-para-el-médico)
16. [Respaldo, recuperación y bloqueo](#respaldo-recuperación-y-bloqueo)
17. [Idioma, tema y versión](#idioma-tema-y-versión)
18. [Flujo diario recomendado](#flujo-diario-recomendado)
19. [Preguntas frecuentes y problemas](#preguntas-frecuentes-y-problemas)
20. [Límites actuales y privacidad](#límites-actuales-y-privacidad)

## Qué es MisControles

MisControles sirve para que un paciente crónico y sus cuidadores registren, de
forma ordenada y privada:

- medicación, horarios, tomas y adherencia;
- mediciones de signos vitales, antropometría y variables subjetivas;
- notas clínicas para la consulta;
- un informe en PDF y Markdown para llevar al médico.

Todo funciona **sin conexión** y los datos se guardan cifrados en el
dispositivo. No hay servidor en la nube ni sincronización automática todavía:
para mover los datos a otro dispositivo se usa el backup `.zip`.

> MisControles no es un dispositivo médico ni reemplaza la indicación de un
> profesional. No da recomendaciones clínicas ni ajusta dosis.

## Instalación

Los paquetes se publican en
[GitHub Releases](https://github.com/enrique-carbo/mis-controles/releases).

- **Android 9+ (API 28), arm64:** instalar
  `MisControles-v<versión>-arm64-release.apk` (por ejemplo
  `MisControles-v0.1.2-arm64-release.apk`; en releases anteriores se llamaba
  `app-arm64-release.apk`). Hay que
  permitir la instalación desde fuentes desconocidas la primera vez.
- **Linux x64:** instalar el `.deb` con
  `sudo apt install ./MisControles_*_amd64.deb`, o descargar el `.AppImage`,
  darle permiso de ejecución (`chmod +x`) y abrirlo.
- **Windows 10/11 x64:** usar el instalador `.msi` o el `.exe` (NSIS). Como el
  binario no está firmado con un certificado de Windows, SmartScreen puede
  mostrar una advertencia.

Los hashes SHA-256 están en `SHA256SUMS.txt` en cada release.

## Primeros pasos: crear el vault y el Admin

La primera vez que abrís la app se crea el **vault** (la base cifrada con todos
los datos).

1. Completá el nombre del perfil (por ejemplo, el nombre del paciente). Es
   opcional; si lo dejás vacío se usa un nombre por defecto.
2. Podés cargar sexo y fecha de nacimiento (opcionales; sirven para mostrar
   edad y referencias orientativas de cintura).
3. Elegí un **PIN de al menos 6 caracteres**. El PIN protege tu copia de la
   clave del vault; se recomienda más largo que 6.
4. Tocá **Crear vault**.
5. La app muestra una **frase de recuperación de 12 palabras**. Anotala en un
   lugar seguro, fuera del teléfono, y marcá que la guardaste. Esta frase es la
   única forma de recuperar el vault si olvidás el PIN; no se vuelve a mostrar.
6. Si el dispositivo lo permite, podés activar huella/rostro para desbloquear
   más rápido. También podés elegir **Continuar** sin activarla.

Al crear el vault se crea automáticamente el primer miembro con rol **Admin**
(aparece como `Admin` en la app). No hace falta crear un usuario Admin inicial
aparte.

### Desbloquear y bloquear

Al abrir la app de nuevo:

- Ingresá tu **PIN** y tocá **Desbloquear**.
- Si activaste biometría, aparece **Desbloquear con huella o rostro**. Según la
  política configurada, después puede pedirte elegir el miembro e ingresar su
  PIN.
- El botón de candado (**Bloquear**) cierra la sesión y descarta la clave de
  memoria. Hay que volver a desbloquear para entrar.

### Recuperar el acceso con la frase

Si olvidás el PIN:

1. En la pantalla de desbloqueo tocá **¿Olvidaste tu PIN? Recuperar con frase**.
2. Ingresá las 12 palabras de tu frase de recuperación.
3. Definí un **PIN nuevo** (mínimo 6 caracteres) y tocá **Recuperar y entrar**.

Esto reescribe el acceso del Admin con el PIN nuevo. Si perdiste la frase y el
PIN, no se puede recuperar el vault por la app: solo queda restaurar un backup
`.zip` anterior del que tengas PIN o frase.

### Restaurar desde un backup inicial

En la pantalla de desbloqueo también está **Restaurar desde un backup**. Sirve
para mover los datos a otro dispositivo o recuperar un backup `.zip`:

1. Elegí el archivo `.zip`.
2. Elegí el método: **PIN** (el PIN de un miembro incluido en el backup) o
   **Frase de recuperación** (con frase se pide un PIN nuevo para el Admin).
3. Tocá **Restaurar y entrar**.

Restaurar reemplaza el vault local de ese dispositivo e invalida el desbloqueo
biométrico anterior; hay que volver a activarlo si se quiere usar.

## Miembros y roles

### Tipos de usuario

| Rol | Qué puede hacer |
|---|---|
| **Admin** | Todo: configurar el vault y datos del paciente, agregar/editar/eliminar medicamentos, registrar tomas y mediciones, crear notas, gestionar miembros y roles, crear/restaurar backups, regenerar la frase de recuperación, configurar biometría y **generar/compartir informes PDF y Markdown**. |
| **Editor** | Registrar tomas, mediciones, antropometría, ánimo rápido y notas. Puede consultar medicamentos, historial, vitales y antropometría. **No** puede agregar/editar/eliminar medicamentos, ni administrar miembros/backups, ni ver **Informe** o **Datos del paciente**, ni exportar informes. |
| **Lector (Viewer)** | Solo consulta: ve el plan, medicamentos, historial, vitales, notas y antropometría en modo lectura. No registra ni modifica nada y tampoco puede exportar informes. |

Siempre debe quedar al menos un Admin activo. Un miembro no puede cambiar su
propio rol ni revocarse a sí mismo.

### Crear otro miembro o Admin

Solo un Admin puede gestionar miembros:

1. Abrí **Informe** (en móvil, está en el menú ☰; en desktop, en el sidebar).
2. En móvil deslizá hacia abajo hasta **Miembros y roles**.
3. En **Agregar miembro** ingresá:
   - **Nombre** (por ejemplo `Cuidadora`),
   - **Rol** (`Admin`, `Editor` o `Lector`),
   - **PIN** de al menos 6 caracteres.
4. Tocá **Agregar miembro**.

Cada miembro tiene su propio PIN y su propia copia envuelta de la clave del
vault. Para crear otro Admin, elegí el rol `Admin` en el paso anterior. Para
cambiar el rol de un miembro existente, usá el selector que aparece a la derecha
de su nombre.

### ¿Cuántos usuarios soporta la app?

No hay un límite fijo: se pueden agregar varios Admin, Editores y Lectores.
Siempre debe quedar al menos un Admin activo, cada miembro tiene su propio PIN y
su `member_<id>.enc`, y cada uno puede desbloquear el vault con su PIN.

En la práctica conviene tener en cuenta:

- **Velocidad de desbloqueo:** el PIN se prueba contra los envelopes de los
  miembros con Argon2id hasta encontrar el correcto; con más miembros puede
  tardar un poco más.
- **PIN único por miembro:** si dos miembros comparten PIN, el desbloqueo puede
  resolver el primer envelope que coincida y entrar con el miembro/rol
  equivocado.
- **Bloqueo por intentos:** el límite de 5 intentos fallidos es del dispositivo;
  un PIN mal tipeado repetidamente puede bloquear temporalmente el desbloqueo
  para todos (30 s con backoff hasta 15 min).

Ejemplo de organización con 8 miembros activos: 2 Admin, 3 Editores para
cuidadores de días de semana y 3 Editores para cuidadores de fin de semana.

### Usuarios compartidos para cuidadores que rotan

Si un grupo de cuidadores rota cada semana, se puede crear un miembro
**Editor** compartido por turno (por ejemplo `Cuidador Finde (rotativo)`) en
lugar de crear y revocar cuentas todas las semanas. Esto reduce la cantidad de
miembros y acelera el desbloqueo.

Recomendaciones:

- Usar la cuenta compartida solo con rol **Editor** (nunca Admin). El manejo de
  medicamentos, miembros, backups e informes queda en los Admin.
- Si también rota el turno de semana, se puede tener otra cuenta compartida
  (`Cuidador Semana (rotativo)`).
- Cuando una persona pasa a ser fija, crearle su **cuenta individual** con su
  propio PIN; a partir de ese momento debe registrar con su cuenta personal. La
  compartida queda para quienes siguen rotando.
- Cuando alguien deja de rotar, el Admin debe hacer **Cambiar PIN** en la cuenta
  compartida para que el PIN anterior deje de funcionar. Conviene un PIN más
  largo que 6 dígitos.
- La autoría del informe mostrará el nombre de la cuenta compartida (por
  ejemplo `Registrado por: Cuidador Finde (rotativo)`), no el nombre de la
  persona. Si se necesita trazabilidad individual, usar una cuenta por persona.
- Si ya no quedan cuidadores rotativos, se puede revocar la cuenta compartida:
  sus eventos pasados conservan la autoría histórica.
- Los backups anteriores conservan el envelope de la cuenta compartida con el
  PIN que tenía en ese momento; hay que guardar los backups como material
  sensible.

### Cambiar PIN, revocar y quitar acceso

En **Miembros y roles**, sobre otro miembro activo:

- **Cambiar PIN:** pide un PIN nuevo y actualiza el acceso de ese miembro.
- **Revocar:** pide confirmación, borra el acceso del miembro y le impide
  desbloquear el vault. Los eventos que registró conservan su autoría.

Para cambiar el PIN del propio Admin se puede usar la recuperación con frase
desde la pantalla de bloqueo. Revocar un miembro no rota la clave del vault; si
el miembro revocado ya conoce la clave o tiene un backup viejo, hay que tener en
cuenta ese límite (ver [Límites actuales y privacidad](#límites-actuales-y-privacidad)).

### Biometría en tablet compartida

En **Miembros y roles → Biometría del dispositivo** el Admin elige la política:

- **Deshabilitada:** no hay botón biométrico; se entra solo con PIN.
- **Solo Admin:** la biometría desbloquea el vault solo para el Admin.
- **Cualquier miembro (pide miembro + PIN):** la huella/rostro abre la clave del
  dispositivo, pero después la app muestra **¿Quién sos?** para elegir miembro e
  ingresar su PIN. Así la autoría sigue siendo de la persona que registra.

La biometría **nunca identifica al miembro ni asigna autoría**: solo desbloquea
la clave guardada en el Android Keystore. Para activar o desactivar el acceso
biométrico del dispositivo, el Admin entra en **Informe → Acceso con huella o
rostro**.

Si se deshabilita la política, se restaura un backup o se cambia de vault, la
entrada biométrica anterior se invalida.

## Navegación de la app

- **Mobile/tablet:** barra inferior con 5 accesos principales: **Hoy**,
  **Medicamentos**, **Historial**, **Medición** y **Vitales**. El botón **☰**
  del encabezado abre el menú lateral con el resto: **Antropometría**, **Notas**,
  y para Admin **Informe** y **Datos del paciente**. En el menú también están
  idioma, tema, versión y bloqueo.
- **Desktop:** sidebar lateral fija con todas las secciones disponibles según el
  rol.

Si estás en **Notas** o **Informe**, el botón ☰ queda resaltado porque son
secciones que viven en el menú.

## Hoy

La pantalla inicial tiene dos bloques:

### Registro rápido de ánimo

- Aparece una tarjeta con cinco caras (1 a 5) para registrar cómo se siente la
  persona hoy.
- Tocá una sola opción: se guarda una medición de **Ánimo** y la tarjeta
  **desaparece hasta el día siguiente**.
- El registro queda disponible en el historial y en el informe como medición
  subjetiva.
- Los usuarios Lector ven la tarjeta en modo solo lectura.
- Al día siguiente la tarjeta vuelve a aparecer para un nuevo registro diario.

### Plan de hoy

- Elegí la fecha en el selector para ver otro día.
- Se listan las dosis pautadas para esa fecha con su estado.
- Tocá una dosis pendiente para abrir la confirmación:
  - **Confirmar toma** registra la toma (en dos toques: tocar la dosis y
    confirmar).
  - **Omitir dosis** permite escribir un motivo opcional y confirmar la omisión.
- Arriba se muestra el resumen de adherencia del día.
- Las dosis ya registradas no se “desmarcan”; el historial conserva la autoría
  de cada acción.

## Medicamentos

Solo el **Admin** ve los botones para agregar, editar, finalizar o eliminar
medicamentos. Los demás roles pueden consultar la lista y el resumen de pauta.

### Agregar un medicamento

1. Ir a **Medicamentos**.
2. Tocar **Agregar medicamento**.
3. Completar:
   - **Nombre** (obligatorio), por ejemplo `Enalapril`.
   - **Dosis base** (opcional), por ejemplo `10 mg`.
   - **Frecuencia**:
     - **Única dosis:** para vacunas o antibióticos de una sola toma. Se pide
       un solo horario y el medicamento se registra automáticamente como
       tratamiento temporal de un día (inicio = fin).
     - **Todos los días:** uno o más horarios (`09:00`, `21:00`, etc.).
     - **Días de la semana:** elegir los días y, para cada día, horario y dosis
       opcional.
     - **Cada N días:** cada cuántos días se toma (anclado a la fecha de inicio)
       y horarios.
   - **Inicio** (fecha desde la que rige).
   - **Tratamiento temporal:** activarlo si tiene fecha de fin y completar
     **Fin**. La fecha de fin puede ser igual al inicio (por ejemplo una vacuna
     de un solo día): ese día aparece en **Hoy** y al día siguiente pasa a
     **Finalizados** en solo lectura.
   - **Color de etiqueta:** color visual para identificarlo.
4. Tocá **Guardar medicamento**.

### Editar, finalizar, eliminar o reactivar

- **Editar:** abre el mismo formulario. Los cambios de pauta/dosis **rigen desde
  la fecha local de hoy**; las fechas anteriores conservan la pauta anterior (la
  app versiona las revisiones para no reescribir el historial).
- **Finalizar:** disponible en medicamentos activos. Pide confirmación y cierra
  el tratamiento **en el momento**: pasa a **Finalizados** y desaparece de
  **Hoy**, conservando el historial.
- **Eliminar:** solo está dentro del **formulario de edición** y únicamente si
  el medicamento **nunca tuvo tomas registradas** (para errores de carga). En
  ese caso se borra de verdad; si ya tiene tomas, la opción no aparece.
- **Finalizados (N):** sección colapsable debajo de los activos donde aparecen
  los tratamientos finalizados y los temporales vencidos, con su rango de
  fechas o fecha de finalización. Son de solo lectura.
- **Reactivar:** disponible para medicamentos **crónicos** (sin tratamiento
  temporal) que están finalizados (Admin). Devuelve el medicamento a los
  activos y limpia su fecha de fin. Los **tratamientos temporales con fecha de
  fin** (por ejemplo un antibiótico de 3 días) quedan en Finalizados **solo
  lectura** y no se reactivan: si hace falta un nuevo ciclo, se carga con
  **Agregar medicamento**.
- En el **informe**, los medicamentos finalizados se listan con su rango de
  fechas y la marca **Finalizado**.

### Errores comunes al cargar medicamentos

- Si una dosis no aparece en **Hoy**, revisá la fecha seleccionada, que el
  medicamento esté iniciado y no vencido, que el día de la semana esté marcado o
  que corresponda al ciclo **Cada N días**.
- La pauta se interpreta en la zona horaria del perfil (la que tomó la app al
  crear el vault).

## Estados de las dosis y adherencia

En el plan y en el historial cada dosis esperada tiene un estado:

| Estado en la app | Significado |
|---|---|
| **Pendiente** | La dosis está programada y todavía no fue registrada. |
| **Atrasada** | Sigue pendiente después de pasar la hora programada más el margen de tolerancia (por defecto 60 minutos). Se muestra como alerta. |
| **Tomada** | El cuidador confirmó la toma dentro del margen de tolerancia (o antes de que venza). |
| **Tardía** | El cuidador confirmó la toma después de la tolerancia. Cuenta como registrada, pero queda marcada como tardía. |
| **Omitida** | El cuidador indicó explícitamente que no se administró, con motivo opcional. |
| **Sin registro** | Pasaron más de 24 horas desde la hora pautada y la dosis sigue sin registrarse. Es un estado derivado (no se guarda un evento); si se regulariza después, pasa a Tardía u Omitida. |

La **adherencia** es el porcentaje de dosis registradas (tomadas + tardías)
sobre las dosis esperadas del período. Las dosis pendientes y las que quedaron
**sin registro** no suman como tomadas.

En el **Historial**, los puntos de colores del calendario indican el estado:
verde para tomadas, ámbar para tardías, gris para omitidas, rojo para **sin
registro** y claro para pendientes. La lista **Últimas tomas** muestra las
últimas registradas con su fecha y hora.

Una dosis **Sin registro** todavía se puede tocar en el plan para confirmarla
como toma (quedará como **Tardía**) o para registrarla como **Omitida**.

## Historial

- Navegá entre meses con las flechas.
- Cada día muestra un recuadro con los puntos de estado de sus dosis; tocá un
  día para seleccionarlo y ver en el panel derecho su adherencia, el resumen
  (tomadas, tardías, omitidas, pendientes) y el detalle de sus dosis con estado.
- Tocá nuevamente el día o la **X** para volver a **Últimas tomas**.
- Se ve el porcentaje de adherencia y la cantidad de dosis programadas del mes.
- En **Últimas tomas** están las últimas dosis registradas con medicamento,
  dosis y horario.

Las tomas se calculan a partir de la pauta vigente para cada fecha y de los
eventos registrados. Si se editó una pauta, las fechas anteriores usan la
revisión anterior.

## Registro Diario / Medición

En la sección **Medición** (título **Registro Diario**) los roles Admin y Editor
pueden cargar una o varias mediciones juntas. El Lector solo ve el aviso de
solo lectura.

1. Elegí **Fecha** y **Hora** de la medición.
2. Filtrá por categoría o dejá **Todos**:
   - **Signos vitales:** presión arterial (sistólica/diastólica), frecuencia
     cardíaca, frecuencia respiratoria, temperatura y saturación de oxígeno.
   - **Antropométricas:** peso y circunferencia de cintura. La **altura** no
     aparece acá: es constante y se carga en **Antropometría**.
   - **Metabólicas:** glucemia.
   - **Subjetivas:** dolor (1–10) y ánimo (1–5).
3. Completá los valores que quieras guardar (cada campo valida un rango
   razonable).
4. Podés agregar una **Nota** opcional (por ejemplo, “en reposo” o “me sentí
   mareado”).
5. Tocá **Guardar Registro**.

Cada valor guarda además una copia de su definición (unidad, etiqueta,
validación) para que el informe siga siendo legible aunque cambie el idioma o la
configuración.

## Vitales

La sección **Vitales** muestra el historial de mediciones como calendario
mensual, similar al Historial de medicamentos:

- navegación por mes y filtro por variable;
- cantidad de registros del mes;
- calendario con los días que tienen controles marcados y su cantidad de
  registros;
- al tocar un día se abre el **Detalle del día** con hora, valor, unidad y nota
  de cada medición; sin día seleccionado se muestran los **Últimos controles**
  del mes;
- los nombres se traducen al idioma activo.

## Antropometría

La sección **Antropometría** se abre desde el menú ☰ en móvil o el sidebar en
desktop.

- **Altura:** es una variable constante. Se carga **una sola vez** y luego se
  muestra como valor fijo con el botón **Editar altura** para corregir un error
  o un cambio excepcional. Se puede cancelar la edición. El botón de guardar se
  deshabilita si no hay cambios.
- **Peso actual:** se muestra el último peso registrado en **Medición**.
- **Cintura:** se puede cargar o actualizar cuando se quiera; es una variable
  repetible.
- **IMC:** se calcula con el último peso y la altura (`kg/m²`).
- **ICA (índice cintura-altura):** se calcula con cintura y altura.
- La app muestra referencias orientativas de cintura según el sexo del perfil,
  sin emitir recomendaciones clínicas.

Los roles Editor pueden guardar medidas; el Lector las ve en modo lectura.

## Notas clínicas

La sección **Notas** (menú ☰ en móvil o sidebar) sirve para observaciones
generales para la consulta:

- Admin y Editor escriben una nota en el cuadro de texto y tocan **Guardar
  nota**.
- Cada nota queda con fecha, hora y autoría (**Registrado por**).
- Las notas se ordenan de la más reciente a la más antigua.
- El Lector solo puede consultarlas.
- Las notas se incluyen en la sección **Notas** del informe PDF/Markdown.

## Datos del paciente

Solo el **Admin** ve esta sección (menú ☰ o sidebar). Permite editar:

- **Nombre** del paciente/perfil;
- **Sexo**;
- **Fecha de nacimiento** (la app muestra la edad calculada).

Al guardar, los datos se usan en el encabezado del informe y en las referencias
orientativas de antropometría.

## Informe para el médico

**Solo el Admin** ve la sección **Informe** y puede generar o compartir
informes. En móvil, dentro de Informe, primero aparece el generador y más abajo
**Miembros y roles** y **Respaldo y recuperación**.

1. Elegí el rango **Desde** / **Hasta** (por defecto, desde el inicio del mes
   hasta hoy).
2. Elegí el **Idioma del informe** (`Español` o `English`), independiente del
   idioma de la interfaz.
3. Marcá las secciones a incluir:
   - **Medicación**,
   - **Tomas y adherencia**,
   - **Mediciones**,
   - **Gráficos de tendencia**,
   - **Notas**.
4. Tocá **Generar PDF y Markdown**.
5. La app muestra las rutas y tamaños de ambos archivos:
   - **PDF:** informe con encabezado, tablas y gráficos vectoriales de tendencia
     (solo para variables con dos o más puntos; la altura constante no genera
     gráfico).
   - **Markdown:** versión liviana con tablas y resúmenes numéricos, sin
     gráficos.
6. En Android se pueden compartir ambos archivos con **Compartir PDF** y
   **Compartir Markdown** (share sheet del sistema). En desktop quedan guardados
   en Descargas (o en la carpeta `exports` si no hay carpeta de descargas).

> Los informes se guardan **sin cifrar**: compartilos solo por canales seguros y
> con quien corresponda.

## Respaldo, recuperación y bloqueo

Todo lo de esta sección está en **Informe**, solo para Admin (en móvil, más abajo
del generador de informes).

### Crear un backup

1. Tocá **Crear backup (.zip)**.
2. Se muestra la ruta del archivo `.zip` y su tamaño.
3. Guardalo en un lugar seguro.

El backup incluye la base cifrada con SQLCipher, los envelopes de los miembros y
la recuperación del Admin. El archivo sigue protegido por los PIN/frases, pero
conviene tratarlo como material sensible. Los backups hechos con versiones
anteriores (formato 1) se pueden restaurar igual.

### Regenerar la frase de recuperación

- Tocá **Generar nueva frase de recuperación** y confirmá.
- La app muestra una frase nueva una sola vez.
- La frase anterior deja de funcionar.
- No cambia la clave del vault ni el PIN de los miembros.

### Acceso con huella o rostro

Si el dispositivo lo soporta y la política no está deshabilitada, aparece
**Activar** / **Desactivar** en **Acceso con huella o rostro**. Activar guarda la
clave del vault en el Android Keystore protegida por biometría.

### Bloqueo y PIN

- Usá **Bloquear** en el header/sidebar/menú para cerrar la sesión.
- El PIN mínimo es de 6 caracteres.
- Para proteger contra intentos de fuerza bruta, la app aplica un límite
  persistente: después de **5 intentos fallidos** bloquea el desbloqueo con una
  espera que empieza en 30 segundos y crece exponencialmente hasta 15 minutos.
  Un desbloqueo correcto limpia el contador.

## Idioma, tema y versión

- **Idioma:** botón `ES`/`EN` en la pantalla de bloqueo, sidebar desktop y
  menú móvil. Cambia toda la interfaz; el idioma del informe se elige aparte.
- **Tema:** botón de luna/sol para alternar **claro** u **oscuro**. La
  preferencia se recuerda y se aplica a toda la app, incluidos controles nativos.
- **Versión:** se muestra como `v0.1.0` (o la versión instalada) en la
  pantalla de bloqueo, sidebar, header/drawer.
- **Buscar actualizaciones:** botón manual en el menú móvil y el sidebar
  desktop. Consulta los releases estables de GitHub, avisa si hay una versión
  nueva y ofrece **Ver release en GitHub** para descargarla. No se ejecuta en
  segundo plano, no descarga ni instala sola y no envía datos de la app.

## Flujo diario recomendado

1. Desbloqueá el vault con tu PIN (o biometría según la política).
2. En **Hoy**, registrá tu ánimo una vez al día si querés.
3. Confirmá u omití las dosis del **Plan de hoy**.
4. Si corresponde, cargá peso, cintura, presión u otras mediciones en
   **Medición**; la altura se carga solo la primera vez en **Antropometría**.
5. Anotá observaciones en **Notas** si son útiles para la consulta.
6. Cuando vayas al médico, un **Admin** entra en **Informe**, elige fechas,
   secciones e idioma, genera PDF + Markdown y los comparte o guarda.
7. Periódicamente, un **Admin** crea un backup `.zip` y lo guarda fuera del
   dispositivo.

## Preguntas frecuentes y problemas

**No veo la sección Informe ni puedo exportar.**
Solo un Admin activo ve **Informe** y puede generar PDF/Markdown. Si tu usuario
es Editor o Lector, pedile al Admin que genere el informe o que te cambie el rol.

**No puedo agregar, editar ni eliminar medicamentos.**
La gestión de medicamentos es exclusiva del rol Admin. Editor puede registrar
tomas y mediciones, pero no modificar el catálogo de medicamentos.

**No aparece la tarjeta de ánimo en Hoy.**
Ya se registró el ánimo de hoy. La tarjeta vuelve a aparecer al día siguiente
(fecha local). El registro sigue en el historial/informe.

**No encuentro “Altura” en Medición / Registro Diario.**
Es intencional: la altura es constante. Se carga o corrige en **Antropometría**
con **Editar altura**, y no se incluye en los gráficos de tendencia.

**Una dosis no aparece en el plan de hoy.**
Revisá la fecha seleccionada, que el medicamento esté activo (inicio/fin), la
frecuencia elegida (diaria, días de la semana o cada N días) y la zona horaria
del perfil.

**Olvidé el PIN.**
Usá **¿Olvidaste tu PIN? Recuperar con frase** con las 12 palabras. Si no tenés
la frase, restaurá un backup `.zip` con PIN o frase. Sin frase ni backup no hay
forma de recuperar datos cifrados.

**Me pide elegir miembro y PIN después de la huella.**
La política de biometría está en **Cualquier miembro (pide miembro + PIN)**. Es
lo esperado en tablet compartida: la huella abre la clave del dispositivo y el
miembro + PIN definen la autoría.

**No puedo compartir el informe en desktop.**
El share sheet está disponible en Android. En desktop, abrí el archivo PDF o
Markdown desde la ruta que muestra la app.

**Los datos no aparecen en otro dispositivo.**
Todavía no hay sincronización automática. Usá **Crear backup (.zip)** en un
dispositivo y **Restaurar desde un backup** en el otro.

**Quiero adjuntar una foto o un estudio.**
No está soportado: MisControles no guarda fotos, estudios ni adjuntos binarios.

**El build de Windows muestra advertencia de SmartScreen.**
El instalador no está firmado con un certificado de código de Windows; verificá
el checksum y continuá solo si descargaste el archivo del release oficial.

## Límites actuales y privacidad

- **Todo es local:** no hay servidor ni sincronización automática (Fase 4
  pendiente). Institución (Fase 5) también está pendiente.
- **Backups y exportaciones:** los `.zip` contienen datos cifrados, pero los
  informes PDF/Markdown se guardan **sin cifrar**. Los backups viejos no se
  invalidan al revocar un miembro.
- **Rotación de clave (DEK):** al revocar un miembro se elimina su acceso, pero
  la rotación completa de la DEK está diferida fuera del MVP. En un dispositivo
  compartido o institución, ante una revocación sensible conviene regenerar
  frase/PIN y, si hace falta, re-provisionar el dispositivo.
- **PIN:** el límite de intentos protege el uso de la app, no un ataque offline
  sobre un archivo de acceso extraído; usá un PIN largo o frase cuando el riesgo
  sea alto.
- **Datos de salud:** la app no es un dispositivo médico ni emite
  recomendaciones clínicas. Mantené el dispositivo bloqueado y los backups en
  un lugar seguro.
- **Fuera de alcance:** estudios, fotos y cualquier adjunto binario.
