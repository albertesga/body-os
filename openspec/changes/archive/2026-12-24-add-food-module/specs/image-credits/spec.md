## ADDED Requirements

### Requirement: Créditos de recetas
Ajustes SHALL listar el autor, la licencia y el enlace de origen de cada foto y vídeo de receta, y la ficha
de la receta SHALL dar acceso al suyo. Un fichero sin autor o licencia MUST NOT incluirse en la app.

#### Scenario: Ver el crédito
- **WHEN** el usuario abre los créditos desde una receta con foto
- **THEN** ve su autor y su licencia

#### Scenario: Fichero sin licencia
- **WHEN** se añade una foto sin licencia en el catálogo
- **THEN** las pruebas fallan
