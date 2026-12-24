# progress-reports Specification

## Purpose

Informes mensuales y anuales generados desde el historial local: secciones de entrenamiento, adherencia, dimensiones físicas, objetivos, marcas, métricas que faltan y prioridades, guardados como instantánea inmutable.

## Requirements

### Requirement: Informe mensual con quince secciones
La app SHALL generar, para un mes natural `AAAA-MM` en fechas locales, un informe con estas
secciones en orden: resumen, entrenamientos realizados, adherencia semanal, fuerza,
evolución muscular, potencia, velocidad, cardio y VO2max, movilidad, equilibrio, composición
corporal, objetivos y retos, marcas personales, métricas que faltan y próximas prioridades.

#### Scenario: Mes con datos reales
- **WHEN** el usuario completó 9 entrenamientos en noviembre de 2026 y registró su peso el 3 y el 28
- **THEN** el informe de 2026-11 lista los 9 entrenamientos con su fecha y en composición corporal muestra el peso del 28 como valor del mes

#### Scenario: Mes en curso
- **WHEN** se genera el informe del mes actual el día 10
- **THEN** el informe indica "datos hasta el 2026-12-10"

### Requirement: Secciones sin datos
Una sección sin datos en el periodo MUST decir "sin datos en este mes" (o "en este año") en
lugar de mostrar valores de ejemplo, ceros o gráficos vacíos. Una subdimensión sin métrica
en el catálogo ni métricas propias MUST decir "sin métrica en el catálogo".

#### Scenario: Sección sin datos
- **WHEN** no hay ningún resultado de potencia en el mes
- **THEN** la sección Potencia dice "sin datos en este mes" y no dibuja gráfico

#### Scenario: Equilibrio sin métrica en el catálogo
- **WHEN** el catálogo no tiene métricas de equilibrio y el usuario no creó ninguna propia
- **THEN** la sección Equilibrio dice "sin métrica en el catálogo"

### Requirement: Entrenamientos realizados
La sección de entrenamientos SHALL listar las sesiones finalizadas y canceladas del periodo
(fecha local, rutina, duración, series de trabajo y ejercicios) y sus totales: sesiones
completadas y canceladas por separado, duración de las completadas y series de trabajo
completadas en ambas, como en el dashboard. El tonelaje MUST NOT sumarse entre ejercicios
distintos.

#### Scenario: Totales sin tonelaje mezclado
- **WHEN** el mes tiene sesiones de press banca y sentadilla
- **THEN** los totales muestran sesiones, duración y series, y no un tonelaje total

### Requirement: Adherencia semanal
La adherencia SHALL calcularse por semana lunes–domingo que toque el mes, contando solo días
del mes, como sesiones planificadas del calendario (sin descansos) completadas frente a
planificadas. Una semana sin sesiones planificadas MUST mostrarse "sin plan", nunca 0 %.

#### Scenario: Semana parcial
- **WHEN** el mes empieza en jueves y esa semana hay sesiones planificadas el jueves y el sábado, y se completó una
- **THEN** la primera semana muestra "1 de 2" y cuenta solo de jueves a domingo

#### Scenario: Semana sin plan
- **WHEN** una semana no tiene entradas planificadas
- **THEN** su adherencia es "sin plan" y no aparece ningún porcentaje

### Requirement: Dimensiones sin mezclar indicadores
Las secciones de fuerza, potencia, velocidad, cardio y VO2max, movilidad, equilibrio y
composición corporal SHALL tomar sus métricas del mapa versionado de dimensiones del
dashboard y de las métricas propias por categoría. Cada serie (métrica, origen y lado)
SHALL mostrarse aparte con su unidad, gráfico y tabla. Como en el dashboard, una serie usa
solo el origen y el método de cronometraje de su último resultado y SHALL avisar de que hay
resultados de otro origen o método que no se mezclan.

#### Scenario: Cronometrajes distintos no se mezclan
- **WHEN** el sprint de 10 m se midió con fotocélulas en octubre y con cronómetro en noviembre
- **THEN** el informe de noviembre usa solo el resultado con cronómetro, no lo compara con el de fotocélulas y avisa de que hay resultados de otro método excluidos

### Requirement: Fuerza de entrenamiento separada
La sección de fuerza SHALL mostrar el e1RM de entrenamiento por ejercicio como series
propias, separadas de los tests de fuerza, marcadas como estimación.

#### Scenario: Dos orígenes
- **WHEN** hay e1RM de press banca del entrenamiento y un test de 1RM de press banca
- **THEN** la sección de fuerza muestra dos series distintas, cada una con su origen

### Requirement: Evolución muscular
La sección de evolución muscular SHALL mostrar por región muscular las series de trabajo
directas e indirectas del periodo y la tendencia del ejercicio de referencia, el mapa
anatómico con ese estado, y las métricas de resistencia muscular y medidas propias.

#### Scenario: Región entrenada
- **WHEN** en el mes se hicieron 24 series directas de pectoral
- **THEN** la región pectoral muestra 24 series directas y aparece como entrenada en el mapa

### Requirement: Objetivos y retos
El informe SHALL listar los objetivos con su estado y progreso, los intentos y etapas
alcanzadas en el periodo y los objetivos completados en el periodo con su fecha.

#### Scenario: Objetivo completado en el mes
- **WHEN** el usuario marcó como completado un objetivo el 20 del mes
- **THEN** aparece en "Objetivos y retos" como completado con esa fecha

### Requirement: Marcas personales
El informe SHALL listar las marcas personales alcanzadas en el periodo (mejor valor
histórico de una serie según su sentido) con su estado frente a la marca anterior.

#### Scenario: Marca dentro del error
- **WHEN** el CMJ del mes supera la marca anterior en menos que su MDC95 verificado
- **THEN** aparece en marcas personales con el estado "cambio posiblemente no significativo"

### Requirement: Métricas que faltan por medir
El informe SHALL listar, agrupadas por dimensión, las métricas vigentes del catálogo y las
propias activas sin resultado en el periodo.

#### Scenario: Métrica sin medir
- **WHEN** no hay resultado de VO2max en el mes
- **THEN** VO2max aparece en "Métricas que faltan" bajo cardiorrespiratoria

### Requirement: Próximas prioridades explicables
La sección de próximas prioridades SHALL contener solo hechos con la regla y los datos que
los generan: objetivos con fecha en los próximos 60 días, deterioros observados, dimensiones
sin medidas en 3 meses y semanas con sesiones planificadas sin completar. MUST NOT contener
consejos, predicciones ni afirmaciones causales.

#### Scenario: Prioridad con su regla
- **WHEN** un objetivo abierto vence en 20 días
- **THEN** la prioridad dice el objetivo, su fecha y la regla "vence en los próximos 60 días (umbral de producto)"

#### Scenario: Sin prioridades inventadas
- **WHEN** no hay objetivos, deterioros ni plan
- **THEN** la sección solo lista las dimensiones sin medidas, o dice "sin prioridades derivadas de tus datos"

### Requirement: Informe anual
La app SHALL generar, para un año natural, un informe con evolución anual (valor de cada mes
por serie), mejores resultados, objetivos completados y pendientes, progresión física por
dimensión, entrenamiento acumulado (sesiones, duración y series por mes y por región) y
tendencia de cada serie.

#### Scenario: Entrenamiento acumulado
- **WHEN** en 2026 se completaron 120 sesiones
- **THEN** el informe anual muestra 120 sesiones y su reparto por mes

### Requirement: Tendencia anual con mínimo de medidas
La tendencia anual de una serie SHALL ser el estado del primer al último valor del año. Con
menos de 3 medidas de esa serie en el año MUST ser "sin datos suficientes", mostrando
igualmente los valores.

#### Scenario: Tendencia con pocas medidas
- **WHEN** la serie de VO2max tiene 2 medidas en 2026
- **THEN** su tendencia anual es "sin datos suficientes" y se ven los dos valores

### Requirement: Sin puntuación global
Ningún informe MUST calcular ni mostrar puntuación global o por dimensión, media entre
métricas distintas, ranking o porcentaje de "forma física".

#### Scenario: Contrato sin score
- **WHEN** se inspeccionan los tipos del informe
- **THEN** no existe ningún campo de puntuación, media entre métricas ni ranking

### Requirement: Instantánea inmutable
Generar un informe SHALL guardar en SQLite una instantánea con tipo, periodo, fecha de
generación en UTC, desplazamiento horario, versión de métricas y versión de formato. Una
instantánea MUST NOT modificarse; volver a generar SHALL crear un informe nuevo.

#### Scenario: Informe estable tras corregir un dato
- **WHEN** se genera el informe de noviembre y después se corrige un resultado de noviembre
- **THEN** el informe guardado muestra el valor original y uno nuevo generado muestra el corregido

### Requirement: Datos de origen trazables
Todos los datos del informe MUST proceder de la base de datos histórica. La instantánea
SHALL guardar los datos de origen usados: por cada valor, tabla e id del registro, fecha y
valor en SI.

#### Scenario: Trazabilidad
- **WHEN** se abre un informe
- **THEN** cada valor mostrado tiene su registro de origen en la instantánea

### Requirement: Pantalla de informes
La app SHALL tener una pantalla Informes que abre el último guardado y permite generar uno mensual
o anual, listar los guardados con tipo, periodo y fecha de generación, abrirlos, exportarlos y
borrarlos con confirmación. Un informe SHALL empezar con un vistazo y mostrar sus secciones
plegadas, con un control para desplegarlas todas. Abrirlo MUST mostrar su instantánea, no datos
recalculados.

#### Scenario: Generar y abrir
- **WHEN** el usuario elige noviembre de 2026 y pulsa "Generar informe mensual"
- **THEN** el informe aparece en la lista con su fecha de generación y se abre con sus quince secciones

#### Scenario: Borrar con confirmación
- **WHEN** el usuario pulsa borrar en un informe
- **THEN** la app pide confirmación y solo lo borra si confirma

#### Scenario: Entrar con informes guardados
- **WHEN** hay dos informes guardados
- **THEN** se abre el generado más recientemente sin recalcularlo

#### Scenario: Informe largo
- **WHEN** se abre un informe mensual
- **THEN** se ven el vistazo y los nombres de las secciones plegadas, y "Desplegar todo" las muestra completas

#### Scenario: Último informe ilegible
- **WHEN** el último informe guardado no se puede leer
- **THEN** la pantalla muestra el error y permite abrir otro, borrarlo o generar uno nuevo

### Requirement: Visualizaciones
El informe SHALL incluir gráficos temporales (uno por serie, sin puntos inventados, con las
estimaciones distinguidas), tablas, mapa anatómico, progreso de objetivos y tablas de
comparación, con el estado en texto además del color.

#### Scenario: Estado sin depender del color
- **WHEN** se ve una comparación
- **THEN** su estado se lee como texto junto al icono o color
