# goal-attempts Specification

## Purpose

Registro de intentos de un objetivo: etapa, resultado, valor o duración, notas y medios,
con efecto en etapas e hitos y conservación en el historial.

## Requirements

### Requirement: Registrar un intento
El usuario SHALL poder registrar un intento con fecha y hora (por defecto ahora, no futura),
etapa (en habilidades), logrado sí o no, valor opcional en la unidad del objetivo o de la
etapa (segundos o repeticiones), y notas de hasta 2000 caracteres. Rust MUST validar que el
objetivo existe y no está completado ni abandonado, que la etapa pertenece al objetivo y el
rango del valor (duración 0–3600 s, repeticiones 0–1000).

#### Scenario: Intento de L-sit
- **WHEN** el usuario registra en "Tuck L-sit" un intento logrado de 12 s con la nota "codos bloqueados"
- **THEN** el intento aparece en el historial con fecha local, etapa, 12 s y la nota

#### Scenario: Objetivo completado
- **WHEN** el usuario intenta registrar un intento en un objetivo completado
- **THEN** el comando devuelve un error y la UI ofrece reabrirlo

### Requirement: Cronómetro de duración
La pantalla de intento SHALL ofrecer un cronómetro (iniciar, parar, reiniciar) que rellena la
duración en segundos con una décima; el usuario MUST poder editar el valor antes de guardar.

#### Scenario: Cronometrar un hold
- **WHEN** el usuario inicia el cronómetro, lo para a los 14,3 s y guarda
- **THEN** el intento se guarda con `duration_s` 14,3

### Requirement: Registrar progresión
Un intento logrado SHALL marcar su etapa como lograda si la etapa no tiene criterio o el valor
lo cumple; si no lo cumple, se guarda el intento sin marcarla y se explica por qué. El usuario
SHALL poder marcar o desmarcar una etapa a mano. En objetivos libres, un intento con valor
MUST actualizar el actual y los hitos numéricos.

#### Scenario: Criterio cumplido
- **WHEN** el usuario registra un intento logrado de 11 s en "L-sit de 10 segundos"
- **THEN** la etapa queda lograda con la fecha del intento y el nivel actual sube

#### Scenario: Criterio no cumplido
- **WHEN** el usuario registra un intento logrado de 7 s en "L-sit de 10 segundos"
- **THEN** el intento se guarda, la etapa sigue pendiente y la app muestra "7 s de 10 s"

### Requirement: Intentos en objetivos de rendimiento
En un objetivo de rendimiento el intento SHALL guardarse como práctica con notas, valor y
medios opcionales, rotulado "práctica, no cuenta para el objetivo"; el progreso MUST salir
solo de los resultados de evaluación o del e1RM. La UI SHALL ofrecer "Registrar resultado"
que abre el flujo de evaluación de esa métrica, con su comprobación previa.

#### Scenario: Práctica de dead hang
- **WHEN** el usuario registra una práctica de 50 s en su objetivo de dead hang
- **THEN** el intento aparece en el historial y el progreso no cambia

### Requirement: Borrar un intento
El usuario SHALL poder borrar un intento con confirmación; se borran también sus medios. Las
etapas e hitos logrados MUST NOT desmarcarse solos por borrar un intento, y el borrado queda
anotado en el historial del objetivo.

#### Scenario: Borrar intento con vídeo
- **WHEN** el usuario confirma borrar un intento que tiene un vídeo
- **THEN** desaparecen el intento y el archivo del vídeo, y el historial muestra "Intento borrado"
