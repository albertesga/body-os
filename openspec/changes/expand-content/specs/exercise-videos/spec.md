## ADDED Requirements

### Requirement: Vídeo en todos los ejercicios
Todo ejercicio del catálogo SHALL tener un clip local o un tutorial de YouTube comprobado. Los tutoriales MUST seguir las reglas de
«Tutorial de YouTube bajo demanda».

#### Scenario: Ejercicio que no tenía vídeo
- **WHEN** el usuario abre "Curl predicador" con los vídeos de internet encendidos
- **THEN** ve "Ver tutorial" con el título y el canal

#### Scenario: Ejercicio sin vídeo
- **WHEN** un ejercicio del catálogo no tiene clip ni tutorial
- **THEN** el test del catálogo falla
