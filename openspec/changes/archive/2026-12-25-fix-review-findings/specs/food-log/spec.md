## MODIFIED Requirements

### Requirement: Ajustar lo que comiste
Al registrar una comida planificada, «Ya me la he comido» SHALL seguir siendo un toque. Aparte, SHALL poder cambiar
cantidades, quitar, añadir o cambiar ingredientes antes de registrarla, y guardar qué cambió respecto al plan. Las
cantidades SHALL llegar como están en el plato, también las que van en partes de una ración.

#### Scenario: Menos arroz
- **WHEN** había 200 g de arroz y registra 150 g
- **THEN** el día cuenta 150 g y el detalle dice que eran 200 g

#### Scenario: Un cuarto de ración
- **WHEN** el plato lleva 0,25 raciones de un alimento
- **THEN** al apuntarlo siguen siendo 0,25
