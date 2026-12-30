## ADDED Requirements

### Requirement: Variantes con banda, multipower, landmine, polea y mancuerna
El catálogo SHALL tener al menos 339 ejercicios y conservar todos los ids publicados. Los añadidos en esta ampliación SHALL
encontrarse al buscar, tener ilustración, técnica y tutorial, y MUST NOT entrar por sí solos en planes ni propuestas.

#### Scenario: Buscar uno nuevo
- **WHEN** el usuario busca "Zercher"
- **THEN** ve su ficha con ilustración, técnica y tutorial

#### Scenario: Plan en marcha
- **WHEN** el usuario actualiza la app con un plan en marcha
- **THEN** el plan tiene los mismos ejercicios
