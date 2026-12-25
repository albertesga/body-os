# food-tastes Specification

## Purpose

Decir qué gusta y qué no se come para ordenar las propuestas y bloquear lo excluido.

## Requirements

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

### Requirement: Exclusiones
Además de alergias, intolerancias y forma de comer, SHALL poder excluir un alimento, un tipo o un origen por salud, por
religión o ética, por decisión propia o hasta una fecha. Una exclusión SHALL bloquear como una alergia. Las que vienen de
Food OS SHALL poder quitarse, salvo las alergias, que se cambian en su sitio.

#### Scenario: Hasta una fecha
- **WHEN** excluye el alcohol hasta el 31 de enero
- **THEN** nada con alcohol se propone hasta ese día, incluido, y después vuelve solo

#### Scenario: Comida ya planificada
- **WHEN** excluye el cerdo con lomo planificado el sábado
- **THEN** el sábado sigue igual y Semana avisa

### Requirement: Sugerencias de gustos
La app SHALL poder sugerir un gusto a partir de lo que se repite, se quita o se cambia. Está apagado hasta que el
usuario lo enciende. MUST NOT cambiar un gusto sin que lo acepte, ni tocar exclusiones. Al apagarlo, SHALL poder borrar lo
observado.

#### Scenario: Apagado
- **WHEN** no lo ha encendido y quita el brócoli de tres platos
- **THEN** no se guarda ni se sugiere nada

#### Scenario: Aceptar
- **WHEN** acepta "Marcar quinoa como te gusta"
- **THEN** cambia ese gusto y la sugerencia desaparece
