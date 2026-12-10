## ADDED Requirements

### Requirement: Completar sesiones de fuerza
Una sesión de fuerza SHALL completarse al finalizar su entrenamiento registrado (ver
`workout-logging`), guardando la versión de rutina usada. El usuario SHALL poder seguir
marcándola completada u omitida con una nota sin registrar series, y entonces guarda la
versión vigente. Una entrada con un entrenamiento cancelado sigue pendiente y SHALL mostrar
"registro parcial".

#### Scenario: Completar sin registro
- **WHEN** el usuario marca Workout A de hoy como completada sin empezar el entrenamiento
- **THEN** aparece como completada, cuenta en el contador de la semana y no tiene series

#### Scenario: Completada con registro
- **WHEN** el usuario finaliza el entrenamiento de Workout A de hoy
- **THEN** la entrada aparece completada con enlace al registro y la opción "Reabrir" no está disponible

#### Scenario: Cancelada
- **WHEN** el usuario cancela el entrenamiento de Workout B tras 4 series
- **THEN** la entrada sigue pendiente con la marca "registro parcial" y cuenta como pendiente en el contador

### Requirement: Entradas con registro protegidas
Una entrada con un entrenamiento en curso o finalizado MUST NOT poder reabrirse, moverse,
omitirse ni completarse a mano (solo editar su nota). Una entrada con cualquier registro,
también cancelado, MUST NOT poder borrarse. Las entradas sin registro siguen las reglas de
"Reprogramar".

#### Scenario: Borrar con registro
- **WHEN** el usuario intenta borrar Workout A completada con registro
- **THEN** se rechaza con "Esta sesión tiene un registro y no se puede borrar." y la entrada se conserva

## REMOVED Requirements

### Requirement: Marcar completada sin registro en vivo
**Reason**: Ya existe registro de series en vivo; lo sustituye "Completar sesiones de fuerza".
**Migration**: Las entradas ya completadas conservan su estado y versión; no tienen series.
