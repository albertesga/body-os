## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Cambios en el temario de música
Al cambiar el temario, la app MUST conservar las sesiones hechas, sus notas y las tarjetas que el usuario ya tenía. Las opciones de gusto SHALL
ponerse al día sin quitar ninguna que el usuario haya elegido.

#### Scenario: Una sesión hecha con el temario anterior
- **WHEN** hizo la sesión 6 cuando era "Ritmo de house" y actualiza la app
- **THEN** la 6 sigue hecha y la siguiente es la 7

#### Scenario: Una opción retirada
- **WHEN** había elegido "House" entre sus gustos y actualiza la app
- **THEN** la conserva, y quien no la había elegido deja de verla
