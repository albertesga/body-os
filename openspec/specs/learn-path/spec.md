# learn-path Specification

## Purpose

Recorrer los temas de cada dominio en orden y saber cuál toca ahora.

## Requirements

### Requirement: Camino por dominio
Camino SHALL mostrar los temas de cada dominio en orden, agrupados por bloques, con cuántas tarjetas de cada uno
se conocen, y destacar el siguiente. El usuario SHALL poder abrir cualquier tema, no solo el siguiente. En Inglés
SHALL empezar por el nivel declarado.

#### Scenario: Siguiente tema
- **WHEN** el usuario terminó los dos primeros temas de Historia
- **THEN** el tercero aparece destacado con un botón para estudiarlo

#### Scenario: Nivel B1
- **WHEN** el perfil declara B1 en Inglés
- **THEN** el siguiente tema sale del programa de B1+ a B2 y los anteriores siguen accesibles

### Requirement: Ficha de tema
Un tema SHALL mostrar sus tarjetas, sus documentales si tiene y un botón para estudiarlo. Sus tarjetas SHALL
añadirse a la biblioteca al empezar a estudiarlo, sin evidencia de aprendizaje. Añadirlo dos veces MUST NOT
duplicar tarjetas, y una versión nueva del contenido MUST NOT cambiar las que ya tiene el usuario.

#### Scenario: Estudiar un tema
- **WHEN** abre "Defender una opinión" y pulsa "Estudiar este tema"
- **THEN** empieza una sesión con sus tarjetas y quedan en la biblioteca

#### Scenario: Tarjeta editada
- **WHEN** el usuario cambió una tarjeta de un tema y lo vuelve a añadir
- **THEN** su versión no cambia

### Requirement: Añadir todo el contenido
El usuario SHALL poder añadir de una vez todos los temas que falten de sus dominios. La app MUST seguir respondiendo mientras
tanto y MUST decir cuántas tarjetas ha añadido.

#### Scenario: Biblioteca completa
- **WHEN** estudia los ocho dominios de la app y pulsa "Añadir todos los temas" con la biblioteca vacía
- **THEN** tiene las 2.041 tarjetas y ninguna cuenta como aprendida

### Requirement: Economía, Ciencia y Filosofía
Aprender SHALL ofrecer los dominios Economía, Ciencia y Filosofía, con al menos 12 temas y 96 tarjetas cada uno. Cada tarjeta MUST
llevar su fuente. SHALL llegar sin seleccionar y MUST NOT cambiar los dominios, tarjetas ni repasos que ya tiene el usuario.

#### Scenario: Primera vez tras actualizar
- **WHEN** el usuario abre la app actualizada con sus datos de siempre
- **THEN** puede elegir los tres dominios nuevos y sus sesiones siguen igual hasta que lo haga

#### Scenario: Estudiar un tema nuevo
- **WHEN** elige Economía y pulsa "Estudiar este tema" en el primero
- **THEN** empieza una sesión con sus tarjetas

#### Scenario: Dominio propio con el mismo nombre
- **WHEN** el usuario ya había creado un dominio llamado "Economía"
- **THEN** el suyo no cambia y el de la app aparece como "Economía (Plan OS)"

#### Scenario: Copia antigua
- **WHEN** restaura una copia hecha antes de esta versión
- **THEN** recupera sus datos y los dominios nuevos siguen disponibles

### Requirement: Producción musical
Aprender SHALL ofrecer el dominio Producción musical, centrado en electrónica con Ableton Live, con 60 sesiones de taller agrupadas en primeros
pasos, ocho canciones, mezcla, y máster y álbum. Las canciones SHALL ir del techno a la electrónica emocional, los ritmos rotos y el piano
cinematográfico. SHALL llegar sin seleccionar. Su camino SHALL avanzar con las prácticas hechas, y cualquier sesión SHALL poder abrirse o
repetirse.

#### Scenario: Siguiente sesión
- **WHEN** ha hecho las cinco sesiones de primeros pasos
- **THEN** Camino destaca "Ritmo de techno", de la canción 1

#### Scenario: Solo el vídeo
- **WHEN** ve el vídeo y sale sin practicar
- **THEN** la sesión sigue siendo la siguiente

#### Scenario: Saltar a otra canción
- **WHEN** abre una sesión de la canción 5 sin acabar la 1
- **THEN** puede hacerla y la siguiente destacada no cambia

### Requirement: Cambios en el temario de música
Al cambiar el temario, la app MUST conservar las sesiones hechas, sus notas y las tarjetas que el usuario ya tenía. Las opciones de gusto SHALL
ponerse al día sin quitar ninguna que el usuario haya elegido.

#### Scenario: Una sesión hecha con el temario anterior
- **WHEN** hizo la sesión 6 cuando era "Ritmo de house" y actualiza la app
- **THEN** la 6 sigue hecha y la siguiente es la 7

#### Scenario: Una opción retirada
- **WHEN** había elegido "House" entre sus gustos y actualiza la app
- **THEN** la conserva, y quien no la había elegido deja de verla
