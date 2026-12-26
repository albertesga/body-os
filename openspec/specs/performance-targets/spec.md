# performance-targets Specification

## Purpose

Objetivos por métrica (o por e1RM de entrenamiento de un ejercicio) fijados por la persona,
con punto de partida, fecha opcional, progreso y estado, conservando el historial al
cambiarlos.

## Requirements

### Requirement: Objetivo por métrica
El usuario SHALL poder fijar un objetivo para una métrica de evaluación (y lado, si se
mide por lado) o para el e1RM de entrenamiento de un ejercicio, con valor en la unidad de
la métrica (guardado en SI) y fecha límite opcional. Rust MUST validar el rango plausible
de la unidad, que la fecha no sea pasada ni esté a más de 5 años (límite de la app) y que
el destino exista y esté vigente (no archivado ni retirado del catálogo). Solo puede haber un
objetivo activo por destino.

#### Scenario: Fijar objetivo de sprint
- **WHEN** el usuario fija 1,80 s para el 10 m con fecha 30 de marzo de 2027
- **THEN** se guarda `value_si` 1,80, la fecha, el valor actual como punto de partida y la tarjeta muestra "Objetivo 1,80 s · 30 mar 2027"

#### Scenario: Fecha demasiado lejana
- **WHEN** el usuario fija un objetivo con fecha dentro de 6 años
- **THEN** el comando devuelve un error de validación en la fecha

#### Scenario: Valor fuera de rango
- **WHEN** el usuario fija un CMJ objetivo de 300 cm
- **THEN** el comando devuelve un error de validación y no se guarda nada

### Requirement: Editar conserva el historial
Cambiar un objetivo SHALL archivar el activo y crear uno nuevo en una sola transacción.
Archivar un objetivo MUST NOT borrar resultados.

#### Scenario: Cambiar objetivo
- **WHEN** el usuario cambia el objetivo de peso de 72 kg a 73 kg
- **THEN** existe el de 72 kg archivado y el de 73 kg activo

### Requirement: Progreso y estado del objetivo
La app SHALL mostrar el progreso como el camino recorrido desde el punto de partida hasta el
objetivo, en el sentido que marca el objetivo (también para métricas neutras como peso o
cintura), y el estado "alcanzado", "cerca" (≥80 % del camino; umbral de producto sin
referencia, rotulado así), "en curso" o "sin punto de partida". El porcentaje MUST mostrarse
sin decimales y limitarse a 0–100 %.

#### Scenario: Cerca del objetivo
- **WHEN** el peso partió de 78 kg, el objetivo es 73 kg y el actual es 74 kg
- **THEN** el progreso es 80 % y el objetivo aparece en "objetivos cerca" del resumen

#### Scenario: Alcanzado
- **WHEN** el 10 m objetivo es 1,80 s y se registra 1,79 s
- **THEN** el objetivo aparece como "alcanzado"

#### Scenario: Retroceso
- **WHEN** el valor actual está más lejos del objetivo que el punto de partida
- **THEN** el progreso se muestra como 0 % con el texto "por debajo del punto de partida"

### Requirement: Objetivo por métrica compartido con Objetivos
Un objetivo de rendimiento SHALL apuntar a un destino de `performance-targets` (métrica y
lado, o e1RM de un ejercicio) y usar su objetivo activo como única fuente del target, punto
de partida y fecha. Cambiarlo desde Objetivos MUST ser la misma operación que desde
Progreso. Sin objetivo activo, muestra "Sin target activo" y permite fijar uno.

#### Scenario: Mismo target en dos pantallas
- **WHEN** el usuario crea en Objetivos "10 m en 1,80 s" y abre Progreso
- **THEN** la tarjeta del 10 m muestra "Objetivo 1,80 s" y es el mismo registro

#### Scenario: Cambiar el target desde Progreso
- **WHEN** el usuario cambia en Progreso el objetivo del 10 m a 1,75 s
- **THEN** el objetivo de rendimiento muestra 1,75 s y su historial anota el cambio desde 1,80 s

#### Scenario: Ya existe objetivo por métrica
- **WHEN** el usuario crea un objetivo de rendimiento de dead hang y ya había un objetivo activo de 60 s en Progreso
- **THEN** el objetivo de rendimiento usa ese target de 60 s sin crear otro

### Requirement: Plantillas de rendimiento
La app SHALL ofrecer plantillas para press banca (test de evaluación o e1RM de
entrenamiento), dominadas, dead hang, 10 m, salto vertical (CMJ), VO2max (laboratorio o
reloj, sin mezclar) y prensión, que MUST pedir el lado.

#### Scenario: Prensión con lado
- **WHEN** el usuario elige la plantilla de prensión
- **THEN** la app pide izquierda o derecha antes de fijar el target

### Requirement: Más objetivos medibles
La app SHALL ofrecer plantillas para sentadilla, peso muerto (convencional y sumo), press militar, hip thrust, fondos,
plancha frontal y perímetro de cintura, enlazadas a métricas o ejercicios existentes. MUST NOT
sugerir valores ideales de peso o cintura.

#### Scenario: Objetivo de peso muerto
- **WHEN** el usuario elige peso muerto y escribe 140 kg
- **THEN** el objetivo parte de su máximo estimado actual y muestra cuánto falta

#### Scenario: Cintura sin juicio
- **WHEN** el usuario elige perímetro de cintura
- **THEN** escribe su propio valor y la app no propone ninguno

#### Scenario: La cintura se mide
- **WHEN** el usuario abre su objetivo de cintura
- **THEN** la acción principal es "Apuntar medida" y no se le pide registrar intentos ni entrenar

#### Scenario: Cintura sin medida previa
- **WHEN** crea el objetivo de 80 cm sin medidas y después apunta 90 cm
- **THEN** el punto de partida es 90 cm y el objetivo no aparece como logrado

#### Scenario: Cintura en las recomendaciones
- **WHEN** pasan semanas sin medir la cintura
- **THEN** ninguna recomendación pide intentos ni propone un valor intermedio

### Requirement: Diez objetivos medibles más
La app SHALL ofrecer plantillas para plancha lateral, resistencia lumbar, salto horizontal, 20 m, test T, Cooper de 12 minutos,
rodilla a la pared, rotación torácica, sentadilla frontal y remo con barra, enlazadas a métricas o ejercicios existentes. MUST NOT
sugerir un valor ideal.

#### Scenario: Métrica por lado
- **WHEN** el usuario elige plancha lateral
- **THEN** la app pide el lado antes de guardar el objetivo
