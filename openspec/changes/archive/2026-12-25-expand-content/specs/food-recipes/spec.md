## ADDED Requirements

### Requirement: Recetario ampliado
El recetario SHALL tener al menos 727 recetas y conservar todos los ids publicados. Toda receta añadida en esta ampliación MUST
tener foto con autor, licencia y origen, y sus nutrientes MUST salir de sus ingredientes.

#### Scenario: Plato español
- **WHEN** el usuario busca "fabada"
- **THEN** encuentra la receta con su foto, sus pasos y sus nutrientes

#### Scenario: Receta ya planificada
- **WHEN** el usuario tenía planificada una receta anterior y actualiza la app
- **THEN** sigue en su semana sin cambios
