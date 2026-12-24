## ADDED Requirements

### Requirement: Añadir una actividad sin dejar nada a medias
Añadir una actividad a un día SHALL guardarse entera o no guardarse. Si falla, lo que el usuario quitó a mano ese
día MUST seguir quitado.

#### Scenario: Falla al guardar
- **WHEN** no se puede guardar la actividad añadida
- **THEN** la app muestra el error y la semana tipo no vuelve a poner lo que se había quitado ese día
