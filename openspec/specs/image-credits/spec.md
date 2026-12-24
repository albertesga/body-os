# image-credits Specification

## Purpose

Atribución visible de las ilustraciones de terceros empaquetadas con la app (autor, fuente,
licencia y cambios), como exigen sus licencias abiertas.

## Requirements

### Requirement: Créditos de imágenes
La app SHALL tener en Ajustes una sección "Créditos" que, a partir del catálogo, liste cada
fuente de imágenes con autor, licencia y su URL (como texto, sin abrir enlaces externos), cambios hechos y los ejercicios que la usan.
Las imágenes adaptadas SHALL distribuirse bajo la misma licencia, indicado en
`data/exercises/media/LICENSE.md`.

#### Scenario: Ver créditos
- **WHEN** el usuario abre Ajustes → Créditos
- **THEN** ve Everkinetic y Workout Guide (Bryl Lim) con CC BY-SA 4.0 y el número de ejercicios de cada una

#### Scenario: Enlace desde la ficha
- **WHEN** el usuario pulsa "Créditos" junto a la atribución bajo una imagen
- **THEN** se abre Ajustes → Créditos

### Requirement: Créditos de vídeo
Ajustes → Créditos SHALL listar los clips con autor, licencia, fuente y cambios hechos.

#### Scenario: Ver créditos de clips
- **WHEN** el usuario abre Créditos
- **THEN** ve FitnessScape, CC BY 3.0 y los ejercicios que usan sus clips

### Requirement: Créditos de recetas
Ajustes SHALL listar el autor, la licencia y el enlace de origen de cada foto y vídeo de receta, y la ficha
de la receta SHALL dar acceso al suyo. Un fichero sin autor o licencia MUST NOT incluirse en la app.

#### Scenario: Ver el crédito
- **WHEN** el usuario abre los créditos desde una receta con foto
- **THEN** ve su autor y su licencia

#### Scenario: Fichero sin licencia
- **WHEN** se añade una foto sin licencia en el catálogo
- **THEN** las pruebas fallan
