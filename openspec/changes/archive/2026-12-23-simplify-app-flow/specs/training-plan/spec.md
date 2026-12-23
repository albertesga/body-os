## ADDED Requirements

### Requirement: El plan guardado lleva sus avisos
El plan SHALL incluir, además de las rutinas, los avisos de salud, los huecos sin ejercicio con su
motivo y los ejercicios elegidos que no están en ninguna rutina, para que se vean aunque se haya
creado sin vista previa.

#### Scenario: Plan creado al terminar el onboarding
- **WHEN** el plan se crea sin abrir la vista previa
- **THEN** Plan muestra los avisos, los huecos vacíos y los ejercicios que no tienen sitio
