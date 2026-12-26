## ADDED Requirements

### Requirement: Ejercicios marcados para ganar flexibilidad
El catálogo SHALL marcar los ejercicios que sirven para ganar flexibilidad en isquios, caderas, espalda baja o rotación de
tronco, cada uno con su tipo (fuerza, estiramiento o movilidad) y una indicación propia de cómo hacerlo. La galería SHALL
poder filtrarse por flexibilidad y por zona.

#### Scenario: Filtrar isquios
- **WHEN** el usuario filtra por flexibilidad de isquios
- **THEN** ve ejercicios de fuerza, como el peso muerto rumano, y estiramientos, como la pinza sentado

#### Scenario: Marca inválida
- **WHEN** una marca tiene una zona desconocida, una zona repetida o una indicación vacía
- **THEN** la validación del catálogo falla

### Requirement: Cómo hacerlo para ganar flexibilidad
La ficha de un ejercicio marcado SHALL mostrar sin desplegar un bloque «Para ganar flexibilidad» con la zona, la indicación y
la dosis para ese fin, con su base. MUST NOT prometer que la ganancia es permanente ni que previene lesiones. Un ejercicio sin
marca MUST NOT mostrar el bloque.

#### Scenario: Peso muerto rumano
- **WHEN** el usuario abre la ficha del peso muerto rumano con mancuernas
- **THEN** ve «Para ganar flexibilidad · Isquios», la bajada de 3 segundos y la dosis

#### Scenario: Sin marca
- **WHEN** abre el press de banca
- **THEN** no aparece el bloque

### Requirement: Ejercicios de flexibilidad añadidos
El catálogo SHALL añadir ocho ejercicios de flexibilidad con ilustración, técnica y tutorial, sin que entren por sí solos en
planes ni propuestas. El Jefferson curl MUST avisar de empezar con 5 kg o menos y de consultar antes con dolor de espalda,
hernia, ciática u osteoporosis.

#### Scenario: Jefferson curl
- **WHEN** el usuario abre su ficha
- **THEN** ve el aviso sin desplegar nada

## MODIFIED Requirements

### Requirement: Dosis de movilidad y pliometría
La prescripción orientativa SHALL tener tabla propia para movilidad y pliometría, sin RIR y en segundos
o repeticiones según cómo se registre el ejercicio. En pliometría, repeticiones por series MUST NOT
pasar de 24 por defecto y la nota MUST decir que se para al saltar menos. Cada valor MUST llevar su base. En un ejercicio
marcado para ganar flexibilidad, la ficha SHALL decir que esta es la dosis general y que para ese fin hay otra.

#### Scenario: Estiramiento por tiempo
- **WHEN** el usuario mira la dosis general de un estiramiento que se mide en segundos
- **THEN** ve series y segundos, con un máximo de 60 s en total por ejercicio, y no ve RIR ni repeticiones

#### Scenario: Salto por repeticiones
- **WHEN** se calcula la dosis de un salto medido en repeticiones
- **THEN** el máximo de repeticiones por el número de series no pasa de 24

#### Scenario: Añadir un salto o un estiramiento a una rutina
- **WHEN** el usuario añade a una rutina un salto o un estiramiento
- **THEN** entra con la dosis de su tipo, no con la de un ejercicio de fuerza
