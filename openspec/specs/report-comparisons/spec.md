# report-comparisons Specification

## Purpose

Comparaciones honestas de cada serie del informe con sus referencias (mes anterior, hace 3 y 12 meses; año anterior e inicio del año) y estado en texto que no afirma mejora dentro del error de medición.

## Requirements

### Requirement: Comparaciones del informe mensual
Para cada serie con valor en el mes, el informe mensual SHALL compararla con el mes
anterior, el mismo mes de hace 3 meses y de hace 12 meses, mostrando el valor de referencia
con su fecha, el cambio absoluto en la unidad de la métrica y el relativo en % sin
decimales. Solo se comparan valores de la misma métrica, origen, lado y cronometraje.

#### Scenario: Tres referencias
- **WHEN** el peso fue 76,0 kg en noviembre de 2025, 75,1 kg en agosto de 2026, 74,8 kg en octubre de 2026 y 74,2 kg en noviembre de 2026
- **THEN** el informe de noviembre muestra −0,6 kg (−1 %) frente al mes anterior, −0,9 kg (−1 %) frente a hace 3 meses y −1,8 kg (−2 %) frente a hace un año

#### Scenario: Sin valor en la referencia
- **WHEN** no hay resultado de esa métrica hace 3 meses
- **THEN** esa comparación es "sin datos suficientes" y no muestra cambio

#### Scenario: Unidades ordinales
- **WHEN** la métrica es un nivel de progresión
- **THEN** se muestra el cambio absoluto en niveles y no se muestra %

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

### Requirement: Cinco estados honestos
Cada comparación SHALL tener uno de estos estados, derivado de la regla de cambio del
dashboard y del veredicto de error de medición sin duplicar lógica: sin datos suficientes,
sin variación (cambio 0 a la precisión mostrada), cambio posiblemente no significativo
(dentro del MDC95 verificado), mejora observada o deterioro observado.

#### Scenario: Dentro del error
- **WHEN** el CMJ pasa de 38,0 cm a 39,0 cm y su MDC95 verificado es mayor de 1,0 cm
- **THEN** el estado es "cambio posiblemente no significativo" y no aparece la palabra mejora

#### Scenario: Supera el error
- **WHEN** el cambio en el sentido de mejora supera el MDC95 verificado
- **THEN** el estado es "mejora observada" con la fuente del umbral

#### Scenario: Igual a la precisión mostrada
- **WHEN** el valor pasa de 74,21 kg a 74,24 kg y se muestra con un decimal
- **THEN** el estado es "sin variación"

### Requirement: Mejora sin dato de fiabilidad
Sin dato de fiabilidad verificado, un cambio en el sentido de mejora o empeoramiento SHALL
mostrarse como mejora o deterioro observado con la etiqueta "sin dato de fiabilidad". El
e1RM de entrenamiento MUST llevar siempre esa etiqueta. La app MUST NOT decir que hubo
mejora cuando el cambio está dentro del error de medición conocido.

#### Scenario: Prensión sin dato
- **WHEN** la prensión manual sube 2 kg y no hay dato de fiabilidad verificado
- **THEN** el estado es "mejora observada" con la etiqueta "sin dato de fiabilidad"

### Requirement: Métricas neutras
Una métrica neutra (peso, cintura…) sin objetivo con cambio MUST mostrarse como "cambio
observado, sin valoración", nunca como mejora o deterioro. Con objetivo activo se valora
hacia el objetivo, como en el dashboard.

#### Scenario: Peso sin objetivo
- **WHEN** el peso baja 1,8 kg y no hay objetivo de peso
- **THEN** el estado es "cambio observado, sin valoración"

### Requirement: Comparación anual
El informe anual SHALL comparar, por serie, el último valor del año con el último del año
anterior, con cambio absoluto, relativo y uno de los estados. MUST NOT mezclar indicadores
distintos ni sumar o promediar métricas distintas.

#### Scenario: Año contra año
- **WHEN** el último Cooper de 2025 fue 2400 m y el último de 2026 fue 2650 m sin dato de fiabilidad verificado
- **THEN** el informe anual de 2026 muestra +250 m (+10 %) con "mejora observada · sin dato de fiabilidad"
