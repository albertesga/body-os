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
