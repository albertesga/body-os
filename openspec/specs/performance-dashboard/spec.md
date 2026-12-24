# performance-dashboard Specification

## Purpose

Parte de Progreso que muestra cómo evoluciona el cuerpo de la persona en cinco dimensiones
(muscular, cardio, velocidad y agilidad, movilidad y equilibrio, composición corporal),
cada métrica con su propia tarjeta, gráfico y cambio, sin ninguna puntuación global y sin
afirmar más precisión de la que tienen los datos guardados.

## Requirements

### Requirement: Rendimiento dentro de Progreso
Progreso SHALL abrir con "Mis marcas" en lenguaje llano: qué ejercicios suben, se mantienen o bajan,
la mejor marca de cada uno, el botón para apuntar otra y la evolución del elegido. Después SHALL
mostrar una figura del cuerpo con los músculos entrenados o evaluados, los últimos entrenamientos con
imagen y el primer consejo activo. El mapa con capa de rendimiento y los cinco paneles de dimensión
SHALL estar en "Mi cuerpo". Todos los datos MUST salir de lo guardado, sin valores de ejemplo.

#### Scenario: Primer uso sin datos
- **WHEN** el usuario no ha registrado entrenamientos, marcas ni evaluaciones
- **THEN** Progreso dice que aparecerá tras el primer entrenamiento o al apuntar una marca, ofrece las dos cosas, no dibuja ningún gráfico y "Mi cuerpo" muestra los cinco paneles con "falta por medir"

#### Scenario: Datos reales
- **WHEN** el usuario registró 74,2 kg de peso ayer
- **THEN** la tarjeta "Peso" de composición corporal en "Mi cuerpo" muestra 74,2 kg como valor actual con su fecha

#### Scenario: Figura del cuerpo
- **WHEN** el pectoral está entrenado y el cuádriceps elegido pero sin entrenar
- **THEN** la figura colorea el pectoral con su zona, deja el cuádriceps en gris y el texto nombra los elegidos sin entrenar, sin recuentos ni porcentajes

#### Scenario: Primer consejo
- **WHEN** hay consejos activos
- **THEN** Progreso muestra la frase del primero con su ilustración, sus advertencias y "No es un diagnóstico médico", y abre Consejos al pulsarlo; sin consejos, no ocupa espacio

### Requirement: Sin puntuación global
La app MUST NOT calcular ni mostrar ninguna puntuación global ni por dimensión, ranking,
media entre métricas distintas o porcentaje de "forma física". Los estados del resumen
MUST NOT convertirse en números agregados.

#### Scenario: Contrato sin score
- **WHEN** se inspeccionan los tipos que devuelve `get_dashboard`
- **THEN** no existe ningún campo de puntuación, media entre métricas ni ranking

#### Scenario: Resumen sin recuento puntuado
- **WHEN** hay 4 métricas mejoradas y 1 empeorada
- **THEN** el resumen lista las métricas en cada grupo y no muestra "4/5", "80 %" ni ninguna nota

### Requirement: Cinco dimensiones con subdimensiones
La app SHALL agrupar las métricas en cinco paneles con las subdimensiones del prompt 6:
condición muscular, cardiorrespiratoria, velocidad y agilidad, movilidad y equilibrio, y
composición corporal. La asignación MUST venir de un archivo versionado validado en tests.

#### Scenario: Subdimensiones
- **WHEN** se carga el archivo de dimensiones
- **THEN** condición muscular tiene fuerza, hipertrofia y medidas, resistencia muscular y potencia; cardiorrespiratoria tiene VO2max, FC en reposo, recuperación cardiaca y tests de resistencia; velocidad y agilidad tiene sprint, cambio de dirección, agilidad y reactividad; movilidad y equilibrio tiene tobillo, cadera, hombros, columna torácica y equilibrio; composición corporal tiene peso, cintura, grasa estimada y masa libre de grasa

#### Scenario: Asignación del catálogo
- **WHEN** se valida el archivo de dimensiones
- **THEN** cada `metric_id` existe en el catálogo de evaluación, aparece una sola vez y cada dimensión tiene sus subdimensiones del prompt

### Requirement: Subdimensiones sin métrica y métricas propias
Una subdimensión sin métrica en el catálogo MUST indicar "sin métrica en el catálogo" y
ofrecer crear una métrica propia. Las métricas propias SHALL asignarse a una dimensión
según su categoría, en la subdimensión "Propias".

#### Scenario: Subdimensión sin métrica
- **WHEN** el usuario abre velocidad y agilidad
- **THEN** "Reactividad" aparece como "sin métrica en el catálogo" con el botón "Crear métrica propia"

#### Scenario: Métrica propia
- **WHEN** el usuario tiene la métrica propia "Muscle-up estricto" en la categoría H con resultados
- **THEN** aparece en condición muscular, subdimensión "Propias"

### Requirement: Tarjeta de métrica
Cada métrica con datos SHALL mostrar valor actual con fecha, valor anterior, cambio
absoluto, cambio porcentual cuando tenga sentido, mejor marca histórica, objetivo y un
gráfico histórico propio. La mejor marca MUST respetar el sentido de mejora y mostrarse
"no aplica" en métricas de sentido neutro. Estimaciones MUST llevar la etiqueta "estimación".

#### Scenario: Sprint
- **WHEN** el 10 m tiene 1,95 s, 1,90 s y 1,93 s
- **THEN** la tarjeta muestra actual 1,93 s, anterior 1,90 s, cambio +0,03 s (+2 %), mejor 1,90 s

### Requirement: Precisión de los valores
Valores y cambios MUST redondearse a la precisión de la unidad (e1RM al incremento de
carga) y el porcentaje mostrarse sin decimales. El cambio porcentual MUST omitirse en
unidades ordinales o si el valor anterior es 0.

#### Scenario: Nivel ordinal
- **WHEN** la progresión de puente pasa de nivel 2 a nivel 3
- **THEN** se muestra +1 nivel y no se muestra porcentaje

#### Scenario: Peso
- **WHEN** el peso tiene dos registros
- **THEN** la mejor marca aparece como "no aplica (sin sentido de mejora)"

### Requirement: Fuerza de entrenamiento separada de los tests
En fuerza, la app SHALL mostrar además una tarjeta por ejercicio con el e1RM de entrenamientos y
marcas apuntadas, etiquetada "entrenamiento · estimación", y MUST NOT mezclarla con el e1RM del test
del mismo ejercicio ni con otros ejercicios.

#### Scenario: Press banca en test y entrenamiento
- **WHEN** hay e1RM de test de press banca y e1RM de sesiones de press banca
- **THEN** aparecen dos tarjetas distintas, cada una con su serie

### Requirement: Gráfico histórico sin datos inventados
Cada métrica SHALL tener su propio gráfico que solo dibuja valores guardados, sin
interpolar huecos ni extrapolar. Con un solo punto MUST mostrar el punto sin línea; sin
puntos en el periodo MUST mostrar "sin datos en este periodo". Estimaciones MUST dibujarse
con línea discontinua, el objetivo como línea de referencia rotulada y los resultados
corregidos MUST excluirse.

#### Scenario: Un punto
- **WHEN** la cintura tiene un solo registro
- **THEN** el gráfico muestra un punto, ninguna línea y el texto "un solo registro: sin tendencia"

#### Scenario: Hueco
- **WHEN** no hay registros de VO2max entre marzo y junio
- **THEN** la línea une los puntos guardados y no añade puntos en esos meses

### Requirement: Series sin mezclar métodos de medida
Una serie de evaluación MUST NOT mezclar orígenes de medida ni métodos de cronometraje o
medida distintos: se queda con los del último resultado y avisa de que hay otros.

#### Scenario: Cronometraje distinto
- **WHEN** el sprint de 10 m tiene un resultado con vídeo en noviembre y otro con fotocélulas en diciembre
- **THEN** la serie solo muestra el de fotocélulas, no clasifica el cambio y avisa de que hay otro método que no se mezcla

### Requirement: Filtros de periodo
La app SHALL ofrecer los periodos 1 mes, 3 meses, 6 meses, 1 año y todo el histórico,
aplicados a gráficos, cambios del periodo, estado del mapa y resumen. El periodo elegido
MUST mostrarse con sus fechas.

#### Scenario: Cambiar a 3 meses
- **WHEN** el usuario elige 3 meses el 10 de diciembre de 2026
- **THEN** los gráficos muestran del 10 de septiembre al 10 de diciembre y el rótulo dice esas fechas

### Requirement: Comparar con el periodo anterior
El usuario SHALL poder activar "comparar con el periodo anterior" y ver por métrica el
último valor válido de cada periodo y su diferencia. Si falta en alguno MUST mostrarse "sin
dato" en ese periodo.

#### Scenario: Trimestre frente al anterior
- **WHEN** el periodo es 3 meses y el CMJ tiene 38 cm en julio y 41 cm en noviembre
- **THEN** la comparación muestra 38 cm frente a 41 cm, +3 cm, y el aviso de fiabilidad de la métrica

### Requirement: Clasificación del cambio
Cada métrica con al menos dos valores comparables SHALL clasificarse según el último
cambio en el sentido de mejora: "mejorado", "empeorado" o "mantenido" (cambio nulo a la
precisión mostrada o dentro de un error de medición verificado). Si la métrica tiene error
de medición verificado (`assessment-comparison`), SHALL indicar si el cambio lo supera; si
no, MUST mostrar "sin dato de fiabilidad: no se sabe si supera el error".

#### Scenario: Sin fiabilidad verificada
- **WHEN** el sprint de 10 m pasa de 1,93 s a 1,88 s
- **THEN** aparece en "mejorado" con "sin dato de fiabilidad: no se sabe si supera el error"

#### Scenario: Dentro del error verificado
- **WHEN** el knee-to-wall derecho cambia menos que su error de medición verificado
- **THEN** aparece en "mantenido" con "dentro del error de medición" y su fuente

### Requirement: Casos especiales de la clasificación
Métricas de sentido neutro sin objetivo MUST clasificarse como "cambio sin sentido de
mejora" (sube o baja); con objetivo, el sentido lo marca el objetivo y la UI MUST decir
"Hacia tu objetivo" o "Lejos de tu objetivo", nunca que la persona ha mejorado. El e1RM de
entrenamiento MUST requerir 4 o más sesiones o marcas en el periodo; con menos, "sin datos
suficientes".

#### Scenario: Entrenamiento con pocas sesiones
- **WHEN** el press de banca tiene 3 sesiones con e1RM en el periodo
- **THEN** su tarjeta de entrenamiento aparece como "sin datos suficientes" y no en mejorado ni empeorado

#### Scenario: Peso con objetivo
- **WHEN** el objetivo de peso es 73 kg y el peso baja de 78 a 74 kg
- **THEN** la tarjeta dice "Hacia tu objetivo" y no "Ha mejorado"

#### Scenario: Peso sin objetivo
- **WHEN** el peso baja de 75 kg a 74,2 kg sin objetivo
- **THEN** aparece como "Cambio sin sentido de mejora" con "−0,8 kg", sin decir mejorado ni empeorado

### Requirement: Resumen descriptivo
La app SHALL mostrar un resumen con cinco listas: qué ha mejorado, qué se ha mantenido, qué
ha empeorado, qué falta por medir (subdimensiones y métricas del mapa de dimensiones sin
valor en el periodo) y qué objetivos están cerca. Cada elemento MUST enlazar a su tarjeta y
explicar con los datos concretos qué lo pone en esa lista.

#### Scenario: Elemento explicable
- **WHEN** el CMJ aparece en "mejorado"
- **THEN** el elemento dice "38 → 41 cm (20 jul → 18 nov)" y al pulsarlo se abre su tarjeta

### Requirement: Claridad con muchas métricas
Cada panel SHALL mostrar primero las métricas con datos como tarjetas compactas con mini
gráfico, agrupar las que faltan por medir en una sección plegada y expandir una sola
tarjeta a la vez con su gráfico completo. Los paneles SHALL poder plegarse y los que no tienen
ningún dato SHALL empezar plegados.

#### Scenario: Panel con muchas métricas
- **WHEN** condición muscular tiene 12 métricas con datos y 5 sin datos
- **THEN** se ven 12 tarjetas compactas, "Falta por medir (5)" plegado y ninguna tarjeta expandida hasta pulsar una

#### Scenario: Panel sin datos
- **WHEN** movilidad y equilibrio no tiene ninguna métrica con datos en el periodo
- **THEN** su panel aparece plegado, dice que no hay datos y se puede desplegar

### Requirement: 1RM estimado y ejercicios sin carga externa
En el resumen de Progreso el 1RM MUST aparecer como estimado. Los ejercicios sin carga externa
SHALL ofrecer su evolución por repeticiones o tiempo, sin afirmar una tendencia.

#### Scenario: Solo dominadas
- **WHEN** el usuario solo ha registrado dominadas sin lastre
- **THEN** puede abrir su gráfico y Progreso no dice que suba ni que baje
