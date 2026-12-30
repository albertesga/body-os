## ADDED Requirements

### Requirement: Varios tutoriales por ejercicio
Un ejercicio SHALL poder tener más de un tutorial, y al menos 60 ejercicios del catálogo SHALL tener dos o más. La ficha y la sesión
SHALL dejar elegir cuál ver, con su título y canal. Todos MUST seguir las reglas de «Tutorial de YouTube bajo demanda» y Rust MUST
rechazar un vídeo que no sea de ese ejercicio.

#### Scenario: Elegir el segundo
- **WHEN** el usuario abre "Sentadilla trasera" y pulsa el segundo vídeo
- **THEN** se reproduce ese vídeo dentro de la app

#### Scenario: Un solo vídeo
- **WHEN** el ejercicio tiene un solo tutorial
- **THEN** la ficha es igual que ahora

#### Scenario: Vídeo de otro ejercicio
- **WHEN** se pide para un ejercicio un vídeo que no está en su lista
- **THEN** Rust lo rechaza y no entrega ninguna dirección

#### Scenario: Vídeo repetido
- **WHEN** un ejercicio del catálogo tiene dos veces el mismo vídeo
- **THEN** el test del catálogo falla
