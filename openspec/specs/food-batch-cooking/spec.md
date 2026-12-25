# food-batch-cooking Specification

## Purpose

Cocinar una vez para varios días: qué y cuánto, lo que ya está preparado y cómo conservarlo según fuentes oficiales.

## Requirements

### Requirement: Qué cocinar de una vez
Cocinar para varios días SHALL reunir lo que hay que cocinar para las comidas pendientes de los días elegidos, por
alimento y forma de cocinar, con el peso cocinado, el crudo cuando se conoce y para qué comidas es. Los minutos que faltan
MUST decirse y MUST NOT contar como cero.

#### Scenario: Arroz en tres comidas
- **WHEN** tres comidas llevan 150, 200 y 150 g de arroz hervido
- **THEN** ve una tarea de 500 g con sus tres comidas

#### Scenario: Sin minutos
- **WHEN** un alimento no tiene minutos de preparación
- **THEN** lo dice y puede escribirlos

### Requirement: Lo que queda preparado
SHALL poder guardar lo cocinado con su cantidad, día, sitio y, solo si el usuario la escribe, una fecha límite. Lo
preparado SHALL verse en En casa hasta marcarlo como comido o tirado. La app MUST NOT calcular una caducidad.

#### Scenario: Guardar en la nevera
- **WHEN** guarda 500 g de arroz en la nevera sin fecha límite
- **THEN** ve el día en que lo cocinó y ninguna caducidad

#### Scenario: Tirado
- **WHEN** lo marca como tirado
- **THEN** deja de verse y el historial lo conserva

### Requirement: Conservación con su fuente
Los consejos de conservación SHALL salir solo de las fichas oficiales incluidas, con organismo, enlace y fecha de
consulta. Si solo aplica la regla general de las sobras, SHALL decir que es la general. Si la fuente no da un plazo para
ese alimento, MUST decirlo y MUST NOT calcular uno.

#### Scenario: Con plazo
- **WHEN** guarda pollo cocinado
- **THEN** ve el plazo de nevera y congelador de la ficha oficial, con su fuente

#### Scenario: Sin plazo
- **WHEN** guarda arroz cocido
- **THEN** lee que la fuente no da un número de días y las reglas para enfriarlo y recalentarlo

#### Scenario: Abrir la fuente
- **WHEN** pulsa el enlace de una ficha
- **THEN** se abre en el navegador, y solo los enlaces de esas fichas pueden abrirse así
