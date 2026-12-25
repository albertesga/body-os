# learn-map Specification

## Purpose

Ver y crear conexiones entre tarjetas, en un mapa o en una lista, sin que la app invente ninguna.

## Requirements

### Requirement: Conectar tarjetas
Desde su ficha una tarjeta SHALL poder conectarse con otra, también de otro dominio, diciendo cómo se relacionan y por
qué. La conexión SHALL poder cambiarse y quitarse. La app MUST NOT inventar conexiones.

#### Scenario: Entre dominios
- **WHEN** conecta "Discurso fúnebre de Pericles" con "Ethos" como ejemplo
- **THEN** la conexión se ve en las dos fichas

#### Scenario: Repetida
- **WHEN** crea la misma conexión otra vez
- **THEN** la app dice que ya existe

### Requirement: Mapa
Biblioteca SHALL enseñar las conexiones en un mapa que se puede mover, ampliar y filtrar por dominio, y también en una
lista con lo mismo. Al abrirse SHALL mostrar una parte legible. MUST funcionar sin conexión.

#### Scenario: Elegir una tarjeta
- **WHEN** elige una tarjeta en el mapa
- **THEN** ve con qué se conecta y puede abrir su ficha

#### Scenario: Con teclado
- **WHEN** usa la lista
- **THEN** llega a las mismas tarjetas y conexiones que en el dibujo

#### Scenario: Sin conexiones
- **WHEN** no hay ninguna
- **THEN** se explica cómo crear la primera
