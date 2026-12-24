# personal-marks Specification

## Purpose

Que el usuario pueda decir en segundos lo que ha hecho en un ejercicio ("80 kg × 5") y ver cómo evolucionan
sus mejores marcas, vengan de un entrenamiento o apuntadas a mano, sin que cuenten como entrenamiento.

## Requirements

### Requirement: Apuntar una marca
El usuario SHALL poder apuntar una marca de cualquier ejercicio de la biblioteca sin registrar un
entrenamiento: peso y repeticiones, solo repeticiones (con lastre opcional) o segundos (con peso
opcional), según cómo se registre el ejercicio. La fecha SHALL ser hoy salvo que se cambie y el RIR
SHALL ser opcional. Rust MUST validar los valores y rechazar una fecha futura.

#### Scenario: Press de banca
- **WHEN** el usuario toca el press de banca, pone 80 kg y 5 repeticiones y guarda
- **THEN** la marca queda con la fecha de hoy y Progreso muestra "80 kg × 5"

#### Scenario: Plancha
- **WHEN** el usuario apunta una marca de plancha
- **THEN** el formulario pide segundos, no repeticiones

#### Scenario: Dominadas con lastre
- **WHEN** el usuario apunta 5 dominadas con 20 kg
- **THEN** se guardan las repeticiones y el lastre

#### Scenario: Bandas y balón medicinal
- **WHEN** el ejercicio se hace con banda o lanzando un balón medicinal
- **THEN** la marca va por repeticiones y el peso no es obligatorio

#### Scenario: Fecha futura
- **WHEN** la fecha es posterior a hoy
- **THEN** no se guarda y se explica por qué

### Requirement: Mis marcas
Progreso SHALL mostrar un dibujo por ejercicio con su mejor marca, venga de un entrenamiento cerrado o
apuntada a mano, y con cuál se empezó si es distinta. La mejor marca SHALL ser la de más peso, la de
más repeticiones o la de más tiempo, según cómo se registre el ejercicio, y MUST decir cuál de las tres
es. Los ejercicios SHALL ir de la marca más reciente a la más antigua.

#### Scenario: Marca de un entrenamiento
- **WHEN** el usuario cierra un entrenamiento con 82,5 kg × 5 en press de banca, su mayor peso
- **THEN** "Mis marcas" muestra "82,5 kg × 5" sin que tenga que apuntarla

#### Scenario: Con cuál se empezó
- **WHEN** la primera marca fue 60 kg × 8 y la mejor es 80 kg × 5
- **THEN** la tarjeta muestra "80 kg × 5" y "Empezaste con 60 kg × 8"

### Requirement: Evolución de las marcas
Al elegir un ejercicio, la app SHALL dibujar su evolución con los entrenamientos y las marcas, y SHALL
listar las marcas apuntadas a mano con su fecha. Las del mismo día SHALL ser un solo punto. Un
ejercicio por tiempo SHALL dibujar segundos. En uno de peso corporal, las series con lastre SHALL ir
aparte: su mejor marca en texto y, desde dos registros, su propio gráfico.

#### Scenario: Marcas y entrenamientos juntos
- **WHEN** hay dos entrenamientos y una marca apuntada en otro día
- **THEN** el gráfico muestra tres puntos por orden de fecha

#### Scenario: Una marca con lastre
- **WHEN** hay tres sesiones de dominadas libres y una marca de 5 con 20 kg
- **THEN** las repeticiones muestran tres puntos y el texto dice "5 reps con 20 kg"

#### Scenario: Ejercicio por tiempo
- **WHEN** hay tres registros de plancha
- **THEN** el gráfico muestra los segundos de cada uno

### Requirement: Corregir o quitar una marca
El usuario SHALL poder corregir y quitar cualquier marca apuntada a mano. Al quitarla, la app SHALL
ofrecer deshacerlo mientras no se salga de la pantalla. Las marcas de un entrenamiento SHALL
corregirse en ese entrenamiento.

#### Scenario: Valor mal escrito
- **WHEN** el usuario apuntó 800 kg en vez de 80 y lo corrige
- **THEN** la mejor marca, el gráfico y los objetivos usan 80 kg

#### Scenario: Deshacer
- **WHEN** el usuario quita una marca y pulsa "Deshacer"
- **THEN** la marca vuelve con sus valores y su fecha, aunque fuera la única del ejercicio

#### Scenario: Corregir solo las repeticiones
- **WHEN** el usuario corrige las repeticiones de una marca sin tocar el peso
- **THEN** el peso guardado no cambia, tampoco si se muestra en libras

### Requirement: Una marca no es un entrenamiento
Las marcas apuntadas a mano SHALL contar en el 1RM estimado, en su tendencia, en los objetivos de ese
ejercicio y en la fuerza del informe, que MUST guardar qué marca es el origen del valor. MUST NOT
contar en el volumen, las sesiones, el calendario, la comparación de periodos ni los consejos sobre el
entrenamiento. El consejo de objetivo parado SHALL mirar el avance del objetivo, con sus marcas.

#### Scenario: Volumen intacto
- **WHEN** el usuario apunta una marca de sentadilla
- **THEN** las series semanales de cuádriceps y el número de entrenamientos no cambian

#### Scenario: Objetivo de fuerza
- **WHEN** hay un objetivo de 1RM estimado en press de banca y se apunta una marca de hoy
- **THEN** el avance del objetivo usa esa marca, que es el registro más reciente

### Requirement: Marcas sin empujar a máximos
El formulario SHALL decir que se apunta lo ya hecho y que no hace falta probar el máximo, y MUST NOT
proponer una carga superior a la mejor marca guardada.

#### Scenario: Aviso a la vista
- **WHEN** el usuario abre "Apuntar marca" y elige un ejercicio
- **THEN** el texto se ve sin desplegar nada

### Requirement: Corregir no cambia de ejercicio
Corregir una marca SHALL cambiar solo sus valores y su fecha. Una corrección que nombre otro ejercicio MUST
rechazarse sin cambiar nada.

#### Scenario: Ejercicio distinto
- **WHEN** llega una corrección de una marca de press de banca que dice sentadilla
- **THEN** se rechaza y la marca sigue siendo de press de banca con sus valores
