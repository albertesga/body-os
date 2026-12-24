# workout-history Specification

## Purpose

Conservar cada entrenamiento finalizado o cancelado como registro histórico inmutable,
independiente de cambios posteriores en rutinas o ejercicios, y permitir consultarlo.

## Requirements

### Requirement: Registro histórico inmutable
Al finalizar o cancelar una sesión, la app SHALL guardar un registro con inicio y fin (UTC),
duración, estado, nota, versión de rutina (o "libre") y, por ejercicio, `exercise_id`,
nombre, origen, estado, prescripción copiada y series. El registro MUST cambiar solo al
editarlo o eliminarlo. Su estado, versión y prescripción MUST NOT cambiar, y la base de
datos MUST rechazar que una sesión cerrada cambie de estado.

#### Scenario: Escritura rechazada
- **WHEN** una sentencia SQL intenta pasar una sesión finalizada a "en curso"
- **THEN** la operación falla y la sesión sigue finalizada

#### Scenario: Prescripción conservada al editar
- **WHEN** el usuario edita la carga de una serie de un registro de Workout A v2 con sentadilla 3×8–12
- **THEN** el registro sigue mostrando "Workout A v2" y 3×8–12 con la carga nueva

### Requirement: Independencia de rutinas
Editar, versionar, archivar o regenerar una rutina, cambiar ejercicios propios o el
catálogo, o cambiar la unidad MUST NOT alterar ni ocultar registros históricos.

#### Scenario: Rutina editada después
- **WHEN** el lunes se registra Workout A v2 con sentadilla 3×8–12 y el martes la rutina pasa a v3 con prensa 4×10
- **THEN** el registro del lunes sigue mostrando "Workout A v2", sentadilla y 3×8–12 con sus series

#### Scenario: Rutina archivada
- **WHEN** el usuario archiva una rutina con tres sesiones registradas
- **THEN** las tres siguen en el historial con su nombre y versión

#### Scenario: Ejercicio propio archivado
- **WHEN** el usuario archiva un ejercicio propio que aparece en un registro
- **THEN** el registro lo sigue mostrando con el nombre guardado y "ejercicio ya no disponible"

### Requirement: Consulta del historial
La app SHALL listar todos los registros del más reciente al más antiguo como tarjetas ilustradas,
con paginación y con filtros por fechas y ejercicio plegados, y mostrar en cada uno fecha,
nombre, duración, estado, series completadas y ejercicios. El detalle SHALL resumir las series de
cada ejercicio con sus valores en la unidad elegida, y ofrecer todos los datos de cada serie
plegados.

#### Scenario: Filtrar por ejercicio
- **WHEN** el usuario filtra el historial por press de banca
- **THEN** ve solo los registros que contienen series completadas de press de banca, más recientes primero

#### Scenario: Leer un entrenamiento
- **WHEN** el usuario abre una sesión con press de banca a 60 kg de 8 y 7 repeticiones
- **THEN** ve la ilustración, el nombre y "60 kg × 8, 7" en una línea, y el RIR de cada serie al desplegar "Todos los datos"

### Requirement: Editar un entrenamiento registrado
El usuario SHALL poder editar un registro cerrado: valores de cada serie, añadir y quitar
series, quitar un ejercicio, nota, fecha y hora de inicio y duración. Los cambios SHALL
guardarse juntos ("Guardar cambios") o descartarse. Rust MUST validar con las reglas del
registro en vivo y rechazar la edición entera si un valor es inválido. Un ejercicio sin
series SHALL pasar a "omitido". El registro SHALL mostrar "Editado el …".

#### Scenario: Corregir una carga
- **WHEN** el usuario edita una serie de press de banca de 100 kg × 8 a 10 kg × 8 y guarda
- **THEN** el detalle muestra 10 kg × 8 y la etiqueta "Editado el" con la fecha de hoy

#### Scenario: Valor inválido
- **WHEN** el usuario pone RIR 12 en una serie y guarda
- **THEN** se rechaza con un error en la serie y el registro conserva sus valores anteriores

#### Scenario: Quitar un ejercicio
- **WHEN** el usuario quita remo con sus 3 series y guarda
- **THEN** el registro ya no muestra remo ni sus series

#### Scenario: Descartar
- **WHEN** el usuario cambia dos series y pulsa "Descartar"
- **THEN** el registro queda igual que antes y sin "Editado el"

#### Scenario: Cambiar la fecha
- **WHEN** el usuario cambia el inicio de un registro del 9 al 8 de diciembre a las 18:00 locales con 60 min
- **THEN** el historial lo muestra el 8 de diciembre a las 18:00 con 60 min y se guarda en UTC

### Requirement: Eliminar un entrenamiento registrado
El usuario SHALL poder eliminar un registro finalizado o cancelado tras una confirmación que
indique cuántas series y ejercicios se borran, que los informes ya generados no cambian y
que no se puede deshacer. El borrado MUST ser definitivo e incluir sus ejercicios, series,
decisiones de progresión y el objetivo de carga propuesto desde esa sesión. Si el registro
completaba una entrada del calendario y no queda otro registro finalizado de esa entrada,
la entrada SHALL volver a pendiente.

#### Scenario: Eliminar con confirmación
- **WHEN** el usuario pulsa "Eliminar" en un registro con 18 series de 5 ejercicios y confirma
- **THEN** el registro desaparece del historial y de la base de datos

#### Scenario: Cancelar la confirmación
- **WHEN** el usuario pulsa "Eliminar" y luego "Cancelar"
- **THEN** el registro sigue igual

#### Scenario: Entrada del calendario
- **WHEN** el usuario elimina el registro que completó Workout A del lunes
- **THEN** la entrada del lunes vuelve a pendiente y ya se puede mover o borrar

#### Scenario: Objetivo de carga propuesto
- **WHEN** el usuario elimina la sesión donde aceptó subir sentadilla a 82,5 kg
- **THEN** la próxima sesión ya no propone 82,5 kg por esa decisión

### Requirement: Datos derivados coherentes tras editar o eliminar
Tras guardar una edición o eliminar un registro, el historial, el e1RM y la progresión por
ejercicio, las marcas, el dashboard, el volumen, el calendario y las recomendaciones SHALL
reflejar el cambio en la siguiente lectura. Los informes ya generados MUST NOT cambiar. Los
datos importados MUST NOT verse afectados.

#### Scenario: e1RM tras corregir
- **WHEN** el mejor e1RM de press de banca venía de una serie de 100 kg × 8 que se corrige a 10 kg × 8
- **THEN** la progresión y el dashboard dejan de mostrar ese e1RM

#### Scenario: Informe estable
- **WHEN** se genera el informe de noviembre y después se elimina un registro de noviembre
- **THEN** el informe guardado sigue igual y uno nuevo ya no cuenta ese registro

### Requirement: Dolor registrado, a la vista
Si un registro o su nota recogen dolor, su detalle MUST mostrar sin desplegar nada el consejo de
parar si aparece al entrenar y de consultar a un profesional si persiste.

#### Scenario: Entrenamiento con dolor
- **WHEN** el usuario abre una sesión con una serie con dolor 4/10
- **THEN** ve el consejo de parar y de consultar a un profesional si persiste, sin desplegar nada
