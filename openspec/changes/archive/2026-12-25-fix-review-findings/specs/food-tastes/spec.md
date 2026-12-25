## MODIFIED Requirements

### Requirement: Gustos
El usuario SHALL poder decir si un alimento, un tipo de alimento o una forma de cocinar le encanta, le gusta, le da igual
o no le gusta. SHALL notarse en el orden de las recetas, en las propuestas y en los cambios de ingrediente. Un gusto MUST
NOT permitir algo excluido. Lo que se dice de un alimento SHALL mandar sobre lo que se dice de su tipo, también que le da
igual.

#### Scenario: No le gusta
- **WHEN** marca que no le gusta la coliflor
- **THEN** las recetas con coliflor salen más abajo, pero siguen saliendo

#### Scenario: Le da igual, aunque su tipo no le gusta
- **WHEN** no le gustan las verduras y marca que la coliflor le da igual
- **THEN** la coliflor ni sube ni baja las recetas
