# week-planner Specification

## Purpose

Planificar la semana por horas con islas de tiempo de varios temas (cuerpo, comida, aprender y los que
añada el usuario), dar hora a las sesiones del plan de entrenamiento y ver cuánto tiempo se lleva cada
tema.

## Requirements

### Requirement: Semana por horas
La app SHALL mostrar una semana de lunes a domingo por horas, de 06:00 a 24:00, con cada isla en su
día y hora, navegación a la semana anterior, la siguiente y la actual, y la hora actual marcada. Una
isla fuera de ese horario MUST ampliar la vista para verse.

#### Scenario: Isla en su sitio
- **WHEN** hay una isla el martes a las 18:30 de 90 minutos
- **THEN** aparece en la columna del martes entre las 18:30 y las 20:00

#### Scenario: Isla de madrugada
- **WHEN** una isla empieza a las 05:15
- **THEN** la semana empieza a las 05:00 y la isla se ve entera

### Requirement: Crear y editar islas
El usuario SHALL poder crear una isla desde un hueco de la semana o con un botón, y cambiar su
título, tema, día, inicio, duración, nota y si está hecha. La duración MUST estar entre 15 y 720
minutos, terminar antes de medianoche y persistir tras reabrir. Las validaciones MUST repetirse en
Rust.

#### Scenario: Crear desde un hueco
- **WHEN** el usuario pulsa el hueco del jueves a las 17:00
- **THEN** se abre una isla nueva de 60 minutos el jueves a las 17:00 con el nombre enfocado

#### Scenario: Pasa de medianoche
- **WHEN** se guarda una isla a las 23:30 de 60 minutos
- **THEN** se rechaza con un mensaje en el campo de duración y nada cambia

### Requirement: Mover y alargar
El usuario SHALL poder mover y alargar islas arrastrando, en pasos de 15 minutos, y hacer lo mismo
con el teclado, dentro de la semana que se ve, y con el formulario, a cualquier día.

#### Scenario: Arrastrar a otro día
- **WHEN** el usuario arrastra una isla del martes 18:30 al jueves 16:30
- **THEN** la isla queda el jueves a las 16:30 con la misma duración

#### Scenario: Teclado
- **WHEN** una isla tiene el foco y el usuario pulsa la flecha derecha
- **THEN** la isla pasa al día siguiente a la misma hora y conserva el foco

### Requirement: Solapes visibles
Dos islas que coinciden SHALL verse una junto a otra y marcadas como solapadas con algo más que el
color. La app MUST NOT impedir el solape.

#### Scenario: Dos a la vez
- **WHEN** hay islas el viernes a las 13:30 y a las 13:45, ambas de 60 minutos
- **THEN** se ven las dos y su nombre accesible dice "se solapa"

### Requirement: Temas
La app SHALL traer los temas Cuerpo, Comida, Aprender y Familia, y dejar crear otros con nombre y un
color de la paleta. Un tema SHALL poder renombrarse, recolorearse, tener un objetivo semanal
opcional en minutos y archivarse. Los textos sobre cada color MUST tener contraste de 4,5:1 o más.

#### Scenario: Tema propio
- **WHEN** el usuario crea el tema "Lectura"
- **THEN** puede elegirlo en cualquier isla y sigue ahí tras reabrir

#### Scenario: Deshacer con el tema archivado
- **WHEN** el usuario quita una isla de un tema archivado y pulsa "Deshacer"
- **THEN** la isla vuelve con su tema

#### Scenario: Archivar con islas
- **WHEN** el usuario archiva un tema con islas pasadas
- **THEN** esas islas conservan su nombre y color, y el tema deja de ofrecerse en las nuevas

### Requirement: Entrenos por colocar
Las sesiones pendientes de la semana que no tengan isla, salvo los días libres, SHALL aparecer en
"Por colocar" con su nombre y duración. Colocar una SHALL darle hora sin duplicarla. Quitar su isla
MUST NOT borrar la sesión.

#### Scenario: Dar hora a un entreno
- **WHEN** el usuario coloca "Workout A" del miércoles a las 18:00
- **THEN** la semana la muestra a esa hora, deja de estar por colocar y Plan sigue mostrando una sola sesión ese día

#### Scenario: Quitar la isla
- **WHEN** el usuario quita la isla de "Workout A"
- **THEN** la sesión vuelve a "Por colocar" y sigue pendiente en Plan

#### Scenario: Entreno terminado
- **WHEN** el usuario finaliza el entrenamiento registrado de esa sesión
- **THEN** su isla aparece hecha y no se puede mover

#### Scenario: Empezar desde la semana
- **WHEN** el usuario abre la isla de una sesión de fuerza pendiente
- **THEN** ve "Empezar" y al pulsarlo se abre la sesión guiada de ese entreno

### Requirement: Proponer semana
La app SHALL proponer hora para las sesiones por colocar de la semana en huecos libres, sin mover
nada de lo ya colocado, sin usar momentos pasados y sin cambiar de día una sesión salvo que no quepa
en el suyo. La propuesta MUST enseñarse antes de guardar y decir cuáles no caben. Con los mismos
datos MUST dar el mismo resultado.

#### Scenario: Esquiva lo ocupado
- **WHEN** el miércoles está ocupado de 18:00 a 19:00 y se propone hora para "Workout A" de 60 minutos ese día
- **THEN** la propuesta no coincide con ese tramo

#### Scenario: Cambia el día con la app abierta
- **WHEN** la semana sigue abierta después de medianoche
- **THEN** el día marcado como hoy cambia solo y la propuesta no usa el día anterior

#### Scenario: Nada guardado sin aceptar
- **WHEN** el usuario ve la propuesta y la cancela
- **THEN** las sesiones siguen por colocar

#### Scenario: No cabe
- **WHEN** no queda ningún hueco para una sesión
- **THEN** la propuesta la nombra y la deja por colocar

### Requirement: Copiar a la próxima semana
El usuario SHALL poder copiar las islas propias de una semana a la siguiente, como pendientes. Las
enlazadas a un entreno MUST NOT copiarse, porque su plan ya crea las sesiones. Tampoco las de un
tema archivado, y una isla idéntica MUST NOT duplicarse.

#### Scenario: Copiar dos veces
- **WHEN** el usuario copia la misma semana dos veces seguidas
- **THEN** la siguiente tiene cada isla una sola vez

### Requirement: Tiempo por tema
La semana SHALL mostrar el tiempo colocado de cada tema y, si tiene objetivo, cuánto falta.

#### Scenario: Con objetivo
- **WHEN** Aprender tiene 30 minutos colocados y un objetivo de 90
- **THEN** se lee "30 min de 1 h 30 min"

### Requirement: Las comidas ocupan sitio
Las comidas planificadas SHALL contar como tiempo ocupado al proponer horas y sumar en el tiempo del tema
Comida, junto a sus islas. Una comida saltada MUST NOT hacer ninguna de las dos cosas. Copiar a la próxima
semana MUST NOT copiar comidas.

#### Scenario: Proponer horas con comidas
- **WHEN** hay cena a las 21:00 y se propone hora para una sesión ese día
- **THEN** la propuesta no coincide con el tramo de 21:00 a 21:30

#### Scenario: Tiempo de Comida
- **WHEN** hay una isla de Comida de 75 minutos y dos comidas planificadas
- **THEN** el tema Comida suma 2 h 15 min

### Requirement: El estudio ocupa sitio
Las sesiones de estudio con hora SHALL contar como tiempo ocupado al proponer horas de los entrenos y sumar en el tiempo
del tema Aprender, junto a sus islas. Una sesión saltada o descartada MUST NOT hacer ninguna de las dos cosas. Copiar a
la próxima semana MUST NOT copiar sesiones de estudio.

#### Scenario: Proponer horas con estudio
- **WHEN** hay Inglés de 19:00 a 19:20 y se propone hora para un entreno ese día
- **THEN** la propuesta no coincide con ese tramo

#### Scenario: Tiempo de Aprender
- **WHEN** hay una isla de Aprender de 60 minutos y dos sesiones de 15
- **THEN** el tema Aprender suma 1 h 30 min

### Requirement: Semana sin nada
Si en la semana no hay nada con hora, el panel MUST decirlo y explicar cómo empezar. MUST NOT decir que todo tiene hora, ni
afirmar nada de las comidas o el estudio si no se han podido leer.

#### Scenario: Semana vacía
- **WHEN** abre una semana sin sesiones, islas, comidas ni estudio
- **THEN** lee que no hay nada con hora y cómo añadir la primera isla

#### Scenario: Comida no se puede leer
- **WHEN** no se pueden leer las comidas y no hay nada más
- **THEN** el panel solo dice que no hay nada por colocar

### Requirement: Entrar a preparar la semana
La Semana SHALL tener un botón para preparar la semana por pasos. MUST abrir la semana que se mira si es futura, la siguiente si hoy es
domingo y la actual en los demás casos.

#### Scenario: Desde una semana futura
- **WHEN** mira la semana siguiente y pulsa «Preparar la semana»
- **THEN** la preparación se abre en esa semana

#### Scenario: Desde una semana pasada
- **WHEN** es miércoles, mira una semana pasada y pulsa «Preparar la semana»
- **THEN** la preparación se abre en la semana actual

### Requirement: Trabajo y Personal
Al elegir el tema de una isla SHALL poder elegirse Trabajo y Personal sin haberlos creado antes, cada uno con un color distinto del de los demás temas
mientras quede alguno libre en la paleta. El tema MUST crearse solo al guardar la isla, una única vez, y ser desde entonces un tema propio como los demás.
Si el usuario lo archivó, MUST NOT volver a ofrecerse.

#### Scenario: Primera isla de trabajo
- **WHEN** crea «Informe» el martes a las 9:00 con el tema Trabajo, que no existía
- **THEN** la isla se ve en violeta y Trabajo aparece en el tiempo de la semana

#### Scenario: Segunda isla
- **WHEN** crea otra isla con Trabajo
- **THEN** usa el mismo tema

#### Scenario: Falla la isla
- **WHEN** elige Trabajo, la isla no se puede guardar y lo reintenta
- **THEN** se guarda con un solo tema Trabajo

#### Scenario: Isla sin nombre
- **WHEN** elige Trabajo y guarda sin nombre, o pasada la medianoche
- **THEN** se dice en su campo y no se crea ningún tema

#### Scenario: Cancelar
- **WHEN** elige Personal y cierra sin guardar
- **THEN** no se crea ningún tema

#### Scenario: Archivado
- **WHEN** ha archivado Trabajo
- **THEN** no sale al elegir tema
