# assessment-comparison Specification

## Purpose

Comparar cada resultado de evaluación con el último, el mejor y los de hace 3, 6 y 12 meses,
y dos meses entre sí, diciendo si la diferencia supera el error de medición solo cuando
hay un dato de fiabilidad verificado, y avisando de métodos distintos y estimaciones.

## Requirements

### Requirement: Referencias de comparación
Para cada resultado la app SHALL mostrar la diferencia absoluta y en porcentaje frente al
último resultado anterior, al mejor histórico y a los de hace 3, 6 y 12 meses. Solo cuentan
resultados no corregidos de la misma métrica, mismo tipo de origen y, si aplica, mismo
lado. El "mejor" MUST respetar el sentido de mejora de la ficha.

#### Scenario: Sprint, menos es mejor
- **WHEN** el historial de 10 m tiene 1,95, 1,90 y 1,93 s y se registra 1,91 s
- **THEN** el mejor histórico es 1,90 s y el nuevo resultado figura como 0,01 s más lento que el mejor

### Requirement: Ventana de hace N meses
"Hace N meses" MUST ser el resultado válido más reciente con fecha entre (fecha − N meses −
31 días) y (fecha − N meses). Si no hay ninguno, la app SHALL mostrar "sin dato".

#### Scenario: Sin dato de hace un año
- **WHEN** la métrica empezó a medirse hace 5 meses
- **THEN** "hace 12 meses" muestra "sin dato"

#### Scenario: Dentro de la ventana
- **WHEN** hoy es 10 de diciembre y hay resultados el 2 y el 20 de agosto
- **THEN** "hace 3 meses" usa el del 20 de agosto

### Requirement: Diferencia dentro del error de medición
Si la métrica tiene un MDC95, error típico o CV puntual verificado (V) para el mismo
protocolo, la app SHALL indicar si la diferencia frente a cada referencia es "dentro del
error de medición" o "mayor que el error de medición", citando el dato y la población del
estudio. Sin dato verificado MUST mostrar "sin dato de fiabilidad verificado; no se puede
saber si el cambio supera el error". La app MUST NOT usar umbrales inventados ni rangos para
este aviso.

#### Scenario: Con MDC verificado
- **WHEN** una métrica tiene MDC95 verificado de 1,5 unidades y la diferencia es 1,0
- **THEN** se muestra "dentro del error de medición (MDC95 1,5; fuente; población)"

#### Scenario: Solo rango de CV
- **WHEN** la única fiabilidad de CMJ es el rango 2,4–4,6 %
- **THEN** no se muestra veredicto y sí el texto "sin dato de fiabilidad verificado"

#### Scenario: Estimaciones
- **WHEN** se comparan dos VO2max de wearable
- **THEN** además del texto anterior aparece "ambos valores son estimaciones"

### Requirement: Comparar meses
La app SHALL permitir elegir dos meses y ver, por métrica con resultados en ambos, el último
resultado válido de cada mes y su diferencia, con clase de evidencia, origen y aviso de
error de medición.

#### Scenario: Octubre frente a diciembre
- **WHEN** el usuario compara octubre y diciembre de 2026
- **THEN** ve una fila por métrica medida en ambos meses, y las medidas solo en uno aparecen como "sin dato" en el otro

### Requirement: Evolución por métrica
La app SHALL mostrar un gráfico temporal por métrica, con estimaciones dibujadas de forma
distinta de las mediciones directas y los resultados corregidos excluidos.

#### Scenario: Gráfico con estimaciones
- **WHEN** una métrica de fuerza tiene e1RM estimados
- **THEN** la línea es discontinua y la leyenda dice "estimación"
