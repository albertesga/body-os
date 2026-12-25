# skill-progressions Specification

## Purpose

Catálogo versionado de habilidades físicas con etapas ordenadas, su fuente o la marca de
progresión sin fuente verificada, y progresiones personalizadas por la persona.

## Requirements

### Requirement: Catálogo de habilidades por categoría
La app SHALL incluir un catálogo versionado de habilidades con id kebab-case inglés estable,
nombre en es y en, categoría (calistenia, movilidad o movimiento), nivel orientativo y etapas
ordenadas, con al menos las 26 habilidades del prompt 7: 12 de calistenia, 7 de movilidad y
7 de movimiento. La carga MUST fallar con ids repetidos, categorías desconocidas, habilidades
sin etapas o criterios fuera de rango.

#### Scenario: Categorías del prompt
- **WHEN** el usuario abre "Nuevo objetivo" y elige Calistenia
- **THEN** ve las 12 habilidades de calistenia del prompt con su número de etapas

#### Scenario: Catálogo inválido
- **WHEN** el catálogo contiene dos habilidades con el id `l-sit`
- **THEN** la carga falla en el test del catálogo

### Requirement: Etapas con criterio opcional
Cada etapa SHALL tener nombre y un criterio opcional: segundos de mantenimiento,
repeticiones o "logrado" (sin número). Las etapas de L-sit MUST ser: support hold, tuck
L-sit, one-leg L-sit, full L-sit, L-sit de 10 s y L-sit de 20 s; las de handstand: pike
hold, wall walk, chest-to-wall handstand, wall shoulder taps, freestanding handstand (sabiendo
salir con rueda o paso) y handstand de 10 s. En ejercicios unilaterales el nombre de la etapa
MUST indicar si las repeticiones son por lado.

#### Scenario: Etapa con criterio de tiempo
- **WHEN** el usuario consulta la etapa 5 de L-sit
- **THEN** ve "L-sit de 10 segundos" con criterio 10 s

### Requirement: Fuente de cada progresión
Cada habilidad SHALL indicar la fuente de su progresión o `source: null`. Con `source: null`
la UI MUST mostrar "Progresión orientativa, sin fuente verificada". Solo se citan fuentes
verificadas (CLAUDE.md, regla 2).

#### Scenario: Sin fuente
- **WHEN** el usuario abre la progresión de front lever y no tiene fuente verificada
- **THEN** ve el rótulo "Progresión orientativa, sin fuente verificada"

### Requirement: Progresiones personalizadas
Al crear un objetivo de habilidad, sus etapas SHALL copiarse del catálogo al objetivo, de
modo que cambios futuros del catálogo no alteren objetivos existentes. El usuario SHALL poder
renombrar, añadir, reordenar y quitar etapas no logradas, y crear una habilidad propia desde
cero (2 a 20 etapas, nombres de 1 a 120 caracteres). Rust MUST validar estos límites y
MUST NOT permitir quitar una etapa lograda.

#### Scenario: Añadir una etapa propia
- **WHEN** el usuario añade "Tuck L-sit en paralelas" entre las etapas 2 y 3 de su L-sit
- **THEN** la progresión del objetivo tiene 7 etapas en ese orden y el catálogo no cambia

#### Scenario: Quitar etapa lograda
- **WHEN** el usuario intenta quitar "Support hold", ya lograda
- **THEN** el comando devuelve un error de validación y la etapa se conserva

#### Scenario: Habilidad propia
- **WHEN** el usuario crea "Skin the cat" con 4 etapas propias
- **THEN** se guarda un objetivo de habilidad de categoría elegida con esas 4 etapas

### Requirement: Aviso de seguridad en habilidades exigentes
Las habilidades marcadas como exigentes (nivel avanzado o carga alta en muñecas, hombros o
columna) y los objetivos de rendimiento SHALL mostrar antes de registrar un intento la pauta
de parada de la app (detener ante dolor, mareo o cualquier síntoma inusual, no reanudar ese
día y consultar a un profesional sanitario si persiste o se repite), rotulada "sin referencia
verificada". El texto MUST NOT diagnosticar.

#### Scenario: Aviso en handstand push-up
- **WHEN** el usuario va a registrar un intento de handstand push-up
- **THEN** ve la pauta de parada, con la derivación a un profesional, antes del botón de guardar

### Requirement: Consejo de dolor en el resto de intentos
Los intentos sin pauta de parada SHALL mostrar el consejo breve de dolor con derivación a un
profesional sanitario. Toda habilidad avanzada del catálogo MUST estar marcada exigente; si
no, la carga del catálogo falla.

#### Scenario: Consejo de dolor en una habilidad no exigente
- **WHEN** el usuario va a registrar un intento de L-sit
- **THEN** ve "Si el dolor aparece al entrenar, para. Si persiste, consulta a un profesional sanitario."

### Requirement: Retos nuevos con ilustración
El catálogo SHALL añadir ocho retos (primera flexión, flexión a una mano, planche, dragon flag,
hollow hold de 60 s, tocar el suelo, curl nórdico y 50 burpees) con sus fases, y todos los retos
SHALL tener una ilustración; si muestra otro ejercicio, la pantalla del reto, empezado o no, MUST decir cuál. La galería SHALL
enseñar primero los de principiante. Los de nivel avanzado MUST marcarse como exigentes.

#### Scenario: Reto de entrada
- **WHEN** un principiante abre el catálogo de retos
- **THEN** encuentra "Primera flexión" con fases desde la pared hasta el suelo

#### Scenario: Imagen de un ejercicio parecido
- **WHEN** el usuario abre el reto "Front lever", empezado o no
- **THEN** lee el nombre del ejercicio que sale en la imagen

#### Scenario: Reto exigente
- **WHEN** el usuario va a registrar un intento de planche
- **THEN** ve antes la pauta de parada

### Requirement: Doce retos más
El catálogo SHALL añadir doce retos con fases, dosis, apoyos e ilustración: 20 flexiones seguidas, 10 fondos, pies a la barra,
sentadilla shrimp, postura del cuervo, elbow lever, dominada en L, saltos dobles a la comba, 100 sentadillas, voltereta, subida
por la pared y equilibrio de cabeza. Los avanzados MUST marcarse como exigentes.

#### Scenario: Reto nuevo
- **WHEN** el usuario empieza "20 flexiones seguidas"
- **THEN** ve sus fases con cuánto practicar y qué ejercicios ayudan

#### Scenario: Reto en curso
- **WHEN** el usuario tenía un reto empezado y actualiza la app
- **THEN** conserva sus fases y sus intentos
