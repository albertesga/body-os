## ADDED Requirements

### Requirement: Un perfil para todos los módulos
La edad, el sexo, la altura y el peso SHALL editarse en un solo sitio, Ajustes, y usarse en Cuerpo y en
Comida. Al traer datos de Food OS MUST mantenerse el perfil que ya había en Plan OS.

#### Scenario: Editar el peso
- **WHEN** el usuario cambia su peso en Ajustes
- **THEN** Cuerpo y Comida usan el nuevo

#### Scenario: Perfiles distintos
- **WHEN** Food OS tenía 80 kg y Plan OS tiene 82 kg
- **THEN** tras la copia el perfil dice 82 kg y el objetivo diario copiado no cambia
