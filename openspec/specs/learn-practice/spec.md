# learn-practice Specification

## Purpose

Practicar ejercicios sueltos y contestar los repasos del día, de modo que cada formato cuente solo como lo que prueba.

## Requirements

### Requirement: Galería de ejercicios
Practicar SHALL mostrar los dieciséis formatos por dominio con su dibujo y una línea de descripción, y empezar una
ronda con una pulsación. Si faltan tarjetas para uno, SHALL decir cuántas y ofrecer el tema que lo resuelve.

#### Scenario: Empezar una ronda
- **WHEN** pulsa "¿En qué siglo?"
- **THEN** empieza una ronda con sus tarjetas de Historia

#### Scenario: Faltan tarjetas
- **WHEN** tiene una sola tarjeta con fecha y mira "¿Qué fue antes?"
- **THEN** lee que hacen falta dos y ve un botón al siguiente tema de Historia

### Requirement: Cada formato prueba lo que prueba
Una respuesta SHALL contar solo como evidencia de lo que entrena su formato, y las opciones falsas SHALL salir de
tarjetas parecidas sin ser también correctas. Una tarjeta aún sin estudiar MUST NOT gastar aquí su primer repaso.

#### Scenario: Emparejar no es recordar
- **WHEN** empareja bien "give up" con su significado
- **THEN** la tarjeta gana como mucho evidencia de reconocimiento

### Requirement: Repasos del día
Practicar SHALL decir cuántos repasos tocan hoy y empezarlos con un botón, en el orden y con los límites del motor.
El usuario SHALL poder aplazarlos, sin que se acumulen como retraso ni se le penalice.

#### Scenario: Repasar
- **WHEN** hay 14 repasos y pulsa "Repasar"
- **THEN** los contesta uno a uno, intenta recordar antes de ver la respuesta y cada uno fija su próxima fecha

#### Scenario: Aplazar
- **WHEN** aplaza los de hoy
- **THEN** pasan a los días siguientes sin mensajes de atraso

### Requirement: Tarea oral
"Tarea oral" SHALL dar la situación, la pregunta y los puntos que cubrir, con tiempo para preparar y para hablar que
se puede parar, y solo después una respuesta modelo. MUST NOT grabar audio.

#### Scenario: Modelo oculto
- **WHEN** todavía está preparando o hablando
- **THEN** la respuesta modelo no se ve
