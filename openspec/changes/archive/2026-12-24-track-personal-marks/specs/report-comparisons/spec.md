## MODIFIED Requirements

### Requirement: Valor del mes
El valor del mes de una serie MUST ser el último resultado válido del mes para evaluaciones
(sin resultados corregidos) y el mejor e1RM del mes, de una sesión o de una marca apuntada a mano, para fuerza de
entrenamiento, redondeado al incremento de carga.

#### Scenario: Último resultado del mes
- **WHEN** hay dos resultados de prensión en noviembre, 44 kg el día 2 y 46 kg el día 25
- **THEN** el valor de noviembre es 46 kg

#### Scenario: Marca del mes
- **WHEN** en noviembre hay una sesión con e1RM 95 kg y una marca apuntada con e1RM 100 kg
- **THEN** el valor de noviembre es 100 kg y su origen es la marca
