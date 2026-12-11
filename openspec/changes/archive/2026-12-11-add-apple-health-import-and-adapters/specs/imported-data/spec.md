## ADDED Requirements

### Requirement: Sueño importado por noche
El sistema SHALL guardar el sueño importado en la tabla `imported_sleep` (una fila por noche
y fuente, con original en segundos y lote), con clave natural única, sin `UPDATE` y con borrado
solo por lote, igual que el resto de datos importados. Ninguna importación SHALL tocar tablas
manuales.

#### Scenario: Reimportar el mismo export
- **WHEN** se importa dos veces el mismo `export.zip` con sueño
- **THEN** la segunda vez todas las noches se cuentan como duplicadas y el total no cambia

#### Scenario: Borrar el lote
- **WHEN** se borra un lote con sueño
- **THEN** desaparecen sus noches, queda el registro del lote marcado como borrado y las tablas manuales no cambian

#### Scenario: Migración desde la versión 10
- **WHEN** se abre una base en la versión 10 con datos importados
- **THEN** se crea `imported_sleep` y los datos existentes no cambian
