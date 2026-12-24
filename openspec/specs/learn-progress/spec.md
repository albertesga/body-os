# learn-progress Specification

## Purpose

Saber cuánto se estudia, se recuerda y se usa de cada dominio, por separado y sin una nota global.

## Requirements

### Requirement: Avance por dominio
Avance SHALL mostrar por dominio, y por separado, el tiempo de estudio, lo recordado sin mirar y lo usado, de los
últimos 30 días y con el número de respuestas en que se apoya. MUST NOT dar una nota global, ni deducir un nivel del
número de tarjetas, ni sacar conclusiones con pocas respuestas.

#### Scenario: Con datos
- **WHEN** en 30 días recordó 42 de 60 preguntas de Inglés
- **THEN** ve "42 de 60 sin mirar" en Inglés, separado de los minutos de estudio

#### Scenario: Pocas respuestas
- **WHEN** solo hay 3 respuestas de Humor
- **THEN** dice que aún son pocas para saberlo, sin porcentaje

#### Scenario: Tarjetas incluidas
- **WHEN** añade todos los temas y no estudia nada
- **THEN** Avance no muestra ningún progreso

### Requirement: Comparar con antes
El usuario SHALL poder abrir un dominio y elegir un periodo de 7 días a un año o todo. La app SHALL compararlo con el
anterior en palabras y solo afirmar un cambio cuando hay respuestas suficientes.

#### Scenario: Sin datos bastantes
- **WHEN** compara dos semanas con 4 respuestas
- **THEN** dice que aún no se puede saber

#### Scenario: Cambio claro
- **WHEN** pasa de recordar 20 de 60 a 50 de 60
- **THEN** dice que recuerda más que antes, con los dos números
