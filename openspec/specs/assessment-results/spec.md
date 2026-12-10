# assessment-results Specification

## Purpose

Registrar resultados de evaluación a mano, separados del entrenamiento, con intentos,
lados, condiciones y origen real o estimado, y conservarlos inmutables: un error se
corrige con un resultado nuevo.

## Requirements

### Requirement: Registro manual de resultados
El usuario SHALL poder registrar un resultado de cualquier métrica no archivada con fecha y
hora (por defecto ahora; guardada en UTC), valor en la unidad de la ficha (guardado en SI),
intentos y notas. La validación MUST repetirse en Rust con rangos plausibles por unidad.

#### Scenario: Registrar peso
- **WHEN** el usuario registra 74,2 kg de peso hoy
- **THEN** se guarda un resultado con `value` 74,2, unidad kg, fecha UTC y clase "personal" (sin fiabilidad leída) con origen "prueba de campo" medido

#### Scenario: Valor fuera de rango
- **WHEN** el usuario introduce un CMJ de 250 cm
- **THEN** el comando devuelve un error de validación y no se guarda nada

### Requirement: Intentos, mejor y media
Para métricas con intentos, la app SHALL guardar cada intento con su valor y si fue válido,
y calcular el resultado según el método de puntuación de la ficha: mejor intento válido,
media de intentos válidos o ambos. Saltos MUST pedir 3 intentos válidos por defecto y
guardar mejor y media; sprints y agilidad 3 a 5 intentos y guardar el mejor tiempo.

#### Scenario: Tres saltos
- **WHEN** el usuario registra CMJ con 38,0, 40,5 y 39,0 cm válidos
- **THEN** el resultado guarda mejor 40,5 cm y media 39,2 cm

#### Scenario: Intento nulo
- **WHEN** en un 10 m registra 1,92 s, un intento inválido por mala salida y 1,88 s
- **THEN** el mejor tiempo es 1,88 s y el intento inválido queda guardado pero no cuenta

### Requirement: Lado derecho e izquierdo
Las métricas por lado (movilidad, prensión manual, plancha lateral, salto unilateral)
SHALL registrar derecho e izquierdo por separado en el mismo resultado y mostrar la
diferencia entre lados sin juzgarla como asimetría patológica.

#### Scenario: Knee-to-wall
- **WHEN** el usuario registra knee-to-wall 11 cm derecho y 8 cm izquierdo
- **THEN** se guardan ambos lados y se muestra "diferencia 3 cm"

### Requirement: Condiciones de la prueba
Cada resultado SHALL poder guardar condiciones: hora local, calentamiento hecho, superficie
o equipo, método de cronometraje o medición, sueño la noche anterior (1–5), entrenamiento
intenso en las 24 h previas, molestias 0–10 y notas. Las condiciones MUST mostrarse al
comparar.

#### Scenario: Comparación con condiciones distintas
- **WHEN** dos sprints de 20 m se midieron uno con fotocélulas y otro con cronómetro manual
- **THEN** la comparación avisa "método de cronometraje distinto: no comparable directamente"

### Requirement: Resultado real o estimado
Cada resultado SHALL indicar su origen: medido en laboratorio, medido en prueba de campo,
estimado por wearable, estimado por fórmula o estimado por báscula de bioimpedancia. Los
estimados MUST mostrarse siempre con la etiqueta "estimación". Un VO2max de laboratorio, uno
de wearable y un entrenamiento MUST NOT mezclarse en la misma serie temporal ni en el mejor
histórico.

#### Scenario: VO2max de wearable
- **WHEN** el usuario registra 48 ml/kg/min del reloj
- **THEN** se guarda en la métrica "VO2max de wearable" con origen "estimado por wearable" y no aparece en la serie de VO2max de laboratorio

#### Scenario: Entrenamiento no es test
- **WHEN** el usuario finaliza una sesión de intervalos 4×4 en el registro de entrenamientos
- **THEN** no se crea ningún resultado de assessment

### Requirement: Protocolos de fuerza con carga externa
Las métricas de fuerza con carga externa SHALL registrar carga, repeticiones y RIR por
intento y calcular e1RM con Epley como `strength-estimation` cuando haya 1–10 repeticiones
efectivas y RIR ≤2, guardado como estimación con `metric_version`. El protocolo por defecto
MUST ser una serie estandarizada submáxima o un AMRAP controlado que termina con RIR 0–1 por
técnica, sin exigir fallo absoluto.

#### Scenario: Press banca estandarizado
- **WHEN** el usuario registra 80 kg × 6 a RIR 2
- **THEN** guarda carga, reps y RIR y muestra el e1RM Epley con 8 reps efectivas (101,3 kg antes de redondear al incremento) como "estimación"

#### Scenario: Demasiadas repeticiones
- **WHEN** registra 60 kg × 14 a RIR 1
- **THEN** guarda la serie y no calcula e1RM, con el motivo "más de 10 repeticiones efectivas"

### Requirement: Dominadas y fondos
Dominadas y fondos SHALL guardar repeticiones limpias, masa corporal y lastre. La ficha MUST
exigir rango de movimiento consistente y sin balanceo, y el formulario MUST pedir confirmarlo.

#### Scenario: Dominadas
- **WHEN** registra 12 dominadas limpias con 75 kg de masa corporal y sin lastre
- **THEN** el resultado es 12 repeticiones con masa corporal y lastre 0 kg guardados

### Requirement: Dead hang
El dead hang SHALL guardar tiempo máximo válido en segundos, tipo de agarre (prono, supino,
mixto, con straps), masa corporal y molestias opcionales con zona y nivel 0–10.

#### Scenario: Molestias registradas
- **WHEN** registra 75 s con agarre prono y molestia 4 en el hombro derecho
- **THEN** se guarda todo y la ficha muestra la pauta de parada ante dolor

### Requirement: Inmutabilidad y correcciones
Un resultado guardado MUST NOT poder modificarse ni borrarse, ni desde la app ni con SQL
directo (la base de datos rechaza UPDATE y DELETE). Para corregir un error, el usuario SHALL
crear una corrección: un resultado nuevo que referencia al anterior. El anterior queda
visible como "corregido" y deja de contar en comparaciones y récords.

#### Scenario: UPDATE rechazado
- **WHEN** una sentencia SQL intenta cambiar el valor de un resultado
- **THEN** la operación falla y el valor original se conserva

#### Scenario: Corregir un error de tecleo
- **WHEN** el usuario corrige un peso de 47,2 kg por 74,2 kg el mismo día
- **THEN** existen ambos resultados, el primero marcado "corregido por" el segundo, y solo cuenta 74,2 kg

### Requirement: Límites de una corrección
Una corrección MUST tener la misma fecha local que el resultado corregido y MUST NOT
convertir una serie submáxima en un 1RM directo sin la comprobación de ese día y la
experiencia requerida.

#### Scenario: Corrección que añade un 1RM directo
- **WHEN** un principiante corrige una serie de 6 repeticiones a RIR 2 por 1 repetición a RIR 0
- **THEN** la corrección se rechaza igual que un 1RM directo nuevo

#### Scenario: Corrección de otro día
- **WHEN** el usuario intenta corregir un resultado del 10 de diciembre con fecha 9 de diciembre
- **THEN** la corrección se rechaza

### Requirement: Historial por métrica
La app SHALL listar todos los resultados de una métrica del más reciente al más antiguo,
incluidos los corregidos (atenuados) y los de métricas archivadas u obsoletas.

#### Scenario: Métrica obsoleta
- **WHEN** una versión del catálogo marca una métrica como obsoleta
- **THEN** sus resultados siguen en el historial con el nombre guardado al medir
