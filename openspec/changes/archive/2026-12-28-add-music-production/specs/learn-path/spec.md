## ADDED Requirements

### Requirement: Producción musical
Aprender SHALL ofrecer el dominio Producción musical, centrado en electrónica con Ableton Live, con 60 sesiones de taller agrupadas en primeros
pasos, ocho canciones, mezcla, y máster y álbum. SHALL llegar sin seleccionar. Su camino SHALL avanzar con las prácticas hechas, y cualquier
sesión SHALL poder abrirse o repetirse.

#### Scenario: Siguiente sesión
- **WHEN** ha hecho las cinco sesiones de primeros pasos
- **THEN** Camino destaca "Ritmo de house", de la canción 1

#### Scenario: Solo el vídeo
- **WHEN** ve el vídeo y sale sin practicar
- **THEN** la sesión sigue siendo la siguiente

#### Scenario: Saltar a otra canción
- **WHEN** abre una sesión de la canción 5 sin acabar la 1
- **THEN** puede hacerla y la siguiente destacada no cambia

## MODIFIED Requirements

### Requirement: Añadir todo el contenido
El usuario SHALL poder añadir de una vez todos los temas que falten de sus dominios. La app MUST seguir respondiendo mientras
tanto y MUST decir cuántas tarjetas ha añadido.

#### Scenario: Biblioteca completa
- **WHEN** estudia los ocho dominios de la app y pulsa "Añadir todos los temas" con la biblioteca vacía
- **THEN** tiene las 2.041 tarjetas y ninguna cuenta como aprendida
