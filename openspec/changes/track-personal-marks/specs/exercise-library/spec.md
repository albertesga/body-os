## MODIFIED Requirements

### Requirement: Historial de rendimiento en la ficha
La ficha SHALL mostrar a la vista "Tu marca": la mejor marca del ejercicio con su fecha, un botón para
apuntar otra y, con dos registros o más, su evolución. Mientras no haya registros SHALL ofrecer
apuntar la primera. La sección MUST NOT mostrar datos ficticios.

#### Scenario: Sin registros
- **WHEN** el usuario abre la ficha de un ejercicio sin registros
- **THEN** la sección "Tu marca" indica que aún no hay ninguna y ofrece apuntarla

#### Scenario: Con registros
- **WHEN** el ejercicio tiene entrenamientos o marcas
- **THEN** la ficha muestra la mejor marca con su fecha y el gráfico de su evolución
