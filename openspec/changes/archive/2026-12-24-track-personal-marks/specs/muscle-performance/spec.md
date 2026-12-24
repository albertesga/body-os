## MODIFIED Requirements

### Requirement: Tendencia de fuerza por músculo
La app SHALL calcular la tendencia del músculo con el e1RM de entrenamiento de su ejercicio
de referencia en el periodo: con menos de 4 registros (sesiones o marcas
apuntadas a mano) con e1RM válido, "sin datos suficientes"; si el mejor de los 3 últimos supera
el mejor anterior, "en mejora"; si no, "estancado" (sin mejora en 3 registros,
performance-analytics). Los de otros ejercicios MUST NOT mezclarse. "En mejora" MUST acompañarse de "al alza, sin saber si
supera la variabilidad normal".

#### Scenario: Estancado
- **WHEN** las sentadillas tienen e1RM 100, 105, 105, 102,5 y 105 kg
- **THEN** el cuádriceps aparece "estancado: sin mejora del e1RM en los 3 últimos registros"

#### Scenario: Sin referencia
- **WHEN** el músculo no tiene ejercicio de referencia o es de peso corporal
- **THEN** la tendencia es "sin datos suficientes" con el motivo
