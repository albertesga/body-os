## ADDED Requirements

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
