# muscle-performance Specification

## Purpose

Estado de cada músculo en el mapa a partir de los datos guardados (seleccionado,
entrenado, evaluado y tendencia de fuerza del ejercicio de referencia) y detalle al
pulsarlo, sin inferir tamaño ni activación muscular del número de series.

## Requirements

### Requirement: Estado de actividad por músculo
Para cada región del mapa y el periodo elegido, la app SHALL calcular en Rust un estado de
actividad: "evaluado" (resultado válido de una métrica ligada a un ejercicio cuyo músculo
principal es el de la región), si no "entrenado" (al menos una serie completada no de
calentamiento de un ejercicio de fuerza con ese músculo como principal; la movilidad y la
pliometría no cuentan), si no "seleccionado, no entrenado" (región en la selección muscular), si
no "sin seleccionar".

#### Scenario: Entrenado sin evaluar
- **WHEN** el usuario completó press de banca la semana pasada y no tiene evaluaciones
- **THEN** el pectoral mayor aparece "entrenado" y el tríceps, secundario en ese ejercicio, no cambia por ello

#### Scenario: Evaluado
- **WHEN** hay un resultado de dominadas máximas en el periodo
- **THEN** el dorsal ancho aparece "evaluado"

#### Scenario: Solo saltos
- **WHEN** el usuario solo ha completado saltos al cajón en el periodo
- **THEN** el cuádriceps no aparece "entrenado"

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

### Requirement: Volumen semanal realizado
La app SHALL calcular por músculo y semana las series directas e indirectas realizadas (series
completadas, no de calentamiento, de entrenamientos finalizados o cancelados), con la misma
regla que `training-volume`, y mostrarlas junto al volumen planificado, etiquetadas
"realizado" y "planificado".

#### Scenario: Realizado frente a planificado
- **WHEN** la semana planificaba 9 series directas de pectoral y se completaron 6
- **THEN** el panel muestra "6 directas realizadas · 9 planificadas"

### Requirement: Detalle al pulsar un músculo
Al pulsar una región con la capa de rendimiento activa, el panel SHALL mostrar: ejercicios
seleccionados del músculo, volumen semanal realizado y planificado de las últimas semanas
del periodo, histórico del e1RM del ejercicio de referencia, última evaluación vinculada con
su fecha y los objetivos de las métricas y ejercicios vinculados. Cada sección sin datos
MUST decirlo.

#### Scenario: Músculo sin datos
- **WHEN** el usuario pulsa el tibial anterior sin ejercicios ni resultados
- **THEN** cada sección muestra su estado vacío ("Sin ejercicios seleccionados", "Sin series realizadas", "Sin evaluaciones", "Sin objetivos")

#### Scenario: Músculo con datos
- **WHEN** el usuario pulsa el pectoral mayor con press de banca de referencia, 6 sesiones y un test de press banca
- **THEN** ve el ejercicio, las series por semana, el gráfico de e1RM del press de banca y el último test con su fecha
