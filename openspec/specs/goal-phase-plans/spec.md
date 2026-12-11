# goal-phase-plans Specification

## Purpose

Fases de un objetivo (etapas o tramos entre hitos) con su plan: práctica principal con dosis
y claves, ejercicios de apoyo de la biblioteca con la prescripción de la app, edición por
el usuario y sesión de entrenamiento desde una fase.

## Requirements

### Requirement: Fases de un objetivo
Un objetivo de habilidad SHALL presentar cada etapa no quitada como una fase, en orden. Un
objetivo de rendimiento o libre SHALL presentar como fases los tramos entre el valor inicial,
sus hitos numéricos y el target, en el sentido del objetivo; sin hitos MUST tener una sola fase.

#### Scenario: Fases de L-sit
- **WHEN** el usuario abre un objetivo de L-sit con 6 etapas y 2 logradas
- **THEN** ve 6 fases: 2 logradas, la 3 "L-sit con una pierna" como actual y 3 pendientes

#### Scenario: Fases de un objetivo libre
- **WHEN** un objetivo libre de 0 a 10 dominadas tiene hitos 3 y 6
- **THEN** ve 3 fases: 0→3, 3→6 y 6→10

### Requirement: Plan de cada fase
Cada fase SHALL poder tener una práctica principal (nombre, dosis y de 2 a 4 claves de
ejecución) y hasta 3 ejercicios de apoyo de la biblioteca. La dosis MUST indicar series,
repeticiones o segundos (por lado cuando aplica), descanso y días por semana.

#### Scenario: Plan de la fase actual
- **WHEN** el usuario abre la fase "Tuck L-sit"
- **THEN** ve la práctica con series, segundos, descanso, días por semana y sus claves, y los ejercicios de apoyo con su pauta y la indicación de que su técnica está en su ficha de la biblioteca

### Requirement: Plan del catálogo
El catálogo SHALL incluir plan para todas las etapas de todas las habilidades. La carga MUST
fallar si falta el plan de una etapa, si una dosis está fuera de rango, si hay más de 3
apoyos, menos de 2 o más de 4 claves, o un `exercise_id` que no existe en la biblioteca.
Las plantillas de rendimiento SHALL incluir apoyos cuando la biblioteca tiene ejercicios
adecuados.

#### Scenario: Id inexistente
- **WHEN** una etapa del catálogo cita el apoyo `tuck-l-sit-machine`, que no está en la biblioteca
- **THEN** la carga del catálogo falla en su test

### Requirement: Base de cada pauta
La práctica principal del catálogo SHALL rotularse "Pauta orientativa, sin referencia
verificada". La pauta de un apoyo MUST salir de la prescripción de la app para su tipo de
ejercicio y mostrar sus bases (verificadas o heurísticas). Solo la pauta que el usuario
cambia SHALL rotularse "Pauta tuya"; los elementos que guarda sin cambios conservan su base. La app MUST NOT presentar estas pautas como prescripción médica.

#### Scenario: Apoyo con base heredada
- **WHEN** la fase propone remo invertido como apoyo
- **THEN** su pauta coincide con la prescripción de la app para ese tipo y muestra sus bases

### Requirement: Copia y objetivos existentes
Al crear un objetivo de habilidad, el plan de cada etapa SHALL copiarse al objetivo, de modo
que cambios futuros del catálogo no lo alteren. Al abrir la base de datos, los objetivos de
habilidad sin plan MUST recibir el plan del catálogo en las etapas cuya habilidad y nombre
coinciden; las demás quedan sin plan. La operación MUST ser idempotente.

#### Scenario: Objetivo creado antes del cambio
- **WHEN** existe un objetivo de handstand creado ayer, con la etapa 2 renombrada
- **THEN** tras actualizar, todas sus fases tienen plan salvo la 2, y abrir la app otra vez no duplica nada

### Requirement: Editar el plan de una fase
El usuario SHALL poder añadir, editar, reordenar y quitar la práctica y los apoyos de una
fase, y volver al plan del catálogo. Rust MUST validar rangos de dosis, longitud de textos,
que los apoyos existan en la biblioteca sin estar archivados, como máximo una práctica y tres
apoyos, y que el objetivo no esté completado ni abandonado.

#### Scenario: Cambiar la dosis
- **WHEN** el usuario cambia la práctica de "Tuck L-sit" a 4 series de 15 s y guarda la fase
- **THEN** la práctica se rotula "Pauta tuya", los apoyos sin cambios conservan sus bases y el catálogo no cambia

#### Scenario: Volver al catálogo
- **WHEN** el usuario pulsa "Volver a la pauta de la app" en esa fase
- **THEN** la fase recupera la práctica y apoyos del catálogo

#### Scenario: Dosis fuera de rango
- **WHEN** el usuario guarda 0 series
- **THEN** el comando devuelve un error de validación y no se guarda nada

### Requirement: Seguridad en el plan
El plan de una fase de una habilidad exigente SHALL mostrar la pauta de parada de la app y el
resto el consejo breve de dolor, con los mismos textos que al registrar un intento.

#### Scenario: Plan de handstand push-up
- **WHEN** el usuario abre una fase de handstand push-up
- **THEN** ve la pauta de parada con derivación a un profesional sanitario
