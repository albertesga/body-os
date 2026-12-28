## ADDED Requirements

### Requirement: Trabajo y Personal
Al elegir el tema de una isla SHALL poder elegirse Trabajo y Personal sin haberlos creado antes, cada uno con un color distinto del de los demás temas
mientras quede alguno libre en la paleta. El tema MUST crearse solo al guardar la isla, una única vez, y ser desde entonces un tema propio como los demás.
Si el usuario lo archivó, MUST NOT volver a ofrecerse.

#### Scenario: Primera isla de trabajo
- **WHEN** crea «Informe» el martes a las 9:00 con el tema Trabajo, que no existía
- **THEN** la isla se ve en violeta y Trabajo aparece en el tiempo de la semana

#### Scenario: Segunda isla
- **WHEN** crea otra isla con Trabajo
- **THEN** usa el mismo tema

#### Scenario: Falla la isla
- **WHEN** elige Trabajo, la isla no se puede guardar y lo reintenta
- **THEN** se guarda con un solo tema Trabajo

#### Scenario: Isla sin nombre
- **WHEN** elige Trabajo y guarda sin nombre, o pasada la medianoche
- **THEN** se dice en su campo y no se crea ningún tema

#### Scenario: Cancelar
- **WHEN** elige Personal y cierra sin guardar
- **THEN** no se crea ningún tema

#### Scenario: Archivado
- **WHEN** ha archivado Trabajo
- **THEN** no sale al elegir tema
