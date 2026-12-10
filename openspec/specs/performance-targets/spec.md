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
