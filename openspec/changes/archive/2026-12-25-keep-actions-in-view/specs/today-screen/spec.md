## ADDED Requirements

### Requirement: Traer los datos de las otras apps desde Hoy
Si se pueden traer los datos de Food OS, de Learn OS o de las dos, Hoy SHALL decirlo justo debajo de lo principal, se haya entrenado ya o no, y
traerlos con un solo botón. Si una de las dos copias falla, la otra SHALL hacerse igualmente y la app MUST decir cuál no ha podido
ser y por qué. Cuando ya no quede nada que traer, el aviso MUST desaparecer.

#### Scenario: Las dos a la vez
- **WHEN** hay datos de Food OS y de Learn OS y pulsa «Traer mis datos»
- **THEN** Comida y Aprender quedan con sus datos, Hoy lo confirma y el aviso desaparece

#### Scenario: Una falla
- **WHEN** los datos de Learn OS están dañados y los de Food OS no
- **THEN** los de Food OS quedan en Plan OS y Hoy dice por qué no se han podido traer los de Learn OS

#### Scenario: Nada que traer
- **WHEN** no hay datos de otras apps o esos módulos ya están configurados
- **THEN** Hoy no lo menciona

### Requirement: El día a la vista en un portátil
Con 1440 × 760 px de ventana, Hoy SHALL enseñar sin desplazarse lo que toca, su botón y la fila del día con sus horas. Mientras queden datos de otra
app por traer, su aviso MAY ir antes y empujar la fila del día.

#### Scenario: Toca una comida
- **WHEN** lo siguiente es una comida con un nombre largo
- **THEN** se ven «Cocinar» y las horas y nombres de lo demás del día

#### Scenario: Un día con dos cosas
- **WHEN** solo hay una sesión y un rato de estudio
- **THEN** se ven las horas de los dos, sin que sus dibujos ocupen media pantalla
