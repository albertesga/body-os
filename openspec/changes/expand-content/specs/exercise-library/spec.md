## ADDED Requirements

### Requirement: Cuarenta ejercicios más
El catálogo SHALL tener al menos 277 ejercicios y conservar todos los ids publicados. Los añadidos en esta ampliación SHALL
encontrarse al buscar y poder elegirse, y MUST NOT entrar por sí solos en planes ni propuestas.

#### Scenario: Buscar uno nuevo
- **WHEN** el usuario busca "patada de tríceps"
- **THEN** ve su ficha con ilustración, técnica y tutorial

#### Scenario: Plan ya creado
- **WHEN** el usuario actualiza la app con un plan en marcha
- **THEN** el plan tiene los mismos ejercicios
