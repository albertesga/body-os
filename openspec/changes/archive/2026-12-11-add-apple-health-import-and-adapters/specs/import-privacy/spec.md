## ADDED Requirements

### Requirement: Export de Apple Health sin salir del equipo
La importación de `export.zip` SHALL leerse solo desde el archivo elegido en el diálogo
nativo abierto por Rust, SHALL no extraer contenido a disco ni transmitirlo, y SHALL no
importar nada sin consentimiento por tipo de dato (incluido el sueño), sin ninguno marcado
de antemano.

#### Scenario: Nada marcado
- **WHEN** se analiza un export de Apple Health
- **THEN** ninguna casilla está marcada y confirmar no está disponible hasta marcar una

#### Scenario: Sin escritura a disco
- **WHEN** se analiza un `export.zip`
- **THEN** no se crea ningún archivo temporal con su contenido
