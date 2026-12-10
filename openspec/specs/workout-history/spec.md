# workout-history Specification

## Purpose

Conservar cada entrenamiento finalizado o cancelado como registro histórico inmutable,
independiente de cambios posteriores en rutinas o ejercicios, y permitir consultarlo.

## Requirements

### Requirement: Registro histórico inmutable
Al finalizar o cancelar una sesión, la app SHALL guardar un registro con inicio y fin (UTC;
la UI muestra la zona local), duración, estado, nota, versión de rutina usada (o "libre") y,
por ejercicio, `exercise_id`, nombre en ese momento, origen, estado, prescripción copiada y
series con todos sus valores. El registro MUST NOT poder modificarse ni borrarse desde la
app, y la base de datos MUST rechazar cualquier UPDATE o DELETE sobre él.

#### Scenario: Escritura rechazada
- **WHEN** un comando o una sentencia SQL intenta cambiar la carga de una serie de una sesión finalizada
- **THEN** la operación falla y la serie conserva su valor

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
La app SHALL listar todos los registros del más reciente al más antiguo, con paginación,
filtro por rango de fechas y por ejercicio, y mostrar en cada uno fecha, nombre, duración,
estado, series completadas y ejercicios. El detalle SHALL mostrar todas las series con sus
valores en la unidad elegida.

#### Scenario: Filtrar por ejercicio
- **WHEN** el usuario filtra el historial por press de banca
- **THEN** ve solo los registros que contienen series completadas de press de banca, más recientes primero
