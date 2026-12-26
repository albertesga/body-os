# food-targets Specification

## Purpose

Fijar objetivos opcionales, su reparto entre comidas, la variedad y lo que suman los días de entreno.

## Requirements

### Requirement: Objetivos completos
Además de energía y proteína, SHALL poder fijarse hidratos, grasa, fibra, verdura, fruta y micronutrientes concretos.
Todos SHALL ser opcionales, y solo hidratos y grasa vienen calculados con la energía. MUST decir de dónde sale cada valor de referencia, y no proponer cantidades de
micronutrientes. Un cambio SHALL valer desde hoy, sin alterar los días anteriores.

#### Scenario: Solo fibra
- **WHEN** fija 30 g de fibra y deja lo demás
- **THEN** el detalle del día compara la fibra y el resto sigue igual

#### Scenario: Micronutriente
- **WHEN** añade hierro con la cantidad que le ha dado su profesional
- **THEN** el día compara el hierro con esa cantidad

### Requirement: Reparto entre comidas
SHALL poder cambiarse qué parte del día lleva cada comida. La suma MUST ser 100 %. Las propuestas SHALL usar el reparto
nuevo y lo planificado MUST NOT cambiar.

#### Scenario: Más en la comida
- **WHEN** pone el 45 % en la comida y ajusta el resto
- **THEN** las propuestas siguientes para la comida llevan más raciones

### Requirement: Días que entrenas
SHALL poder pedirse que los días con sesión en Cuerpo sumen energía, hidratos o las dos cosas. MUST estar apagado por
defecto, sin cantidad sugerida, y decir en el día cuánto se suma y por qué. Una sesión saltada MUST NOT contar. El
objetivo guardado MUST NOT cambiar y el del día MUST NOT bajar de 800 kcal.

#### Scenario: Con regla
- **WHEN** suma 200 kcal y el martes tiene una sesión planificada
- **THEN** el martes compara con 200 kcal más y dice "por tu entreno"

#### Scenario: Se mueve la sesión
- **WHEN** pasa la sesión del martes al miércoles
- **THEN** el miércoles suma y el martes no

#### Scenario: Sin regla
- **WHEN** no la ha encendido
- **THEN** entrenar no cambia ningún objetivo

#### Scenario: Bases separadas
- **WHEN** consulta la semana con la regla encendida
- **THEN** ni la base de Cuerpo ni el fichero de Comida guardan nada nuevo

### Requirement: Variedad
SHALL poder fijarse cuántas veces se repite un plato a la semana y cuántos grupos de alimentos quiere al día. Nutrición
SHALL avisar cuando no se cumple. MUST NOT cambiar las comidas ni llamarlo fallo.

#### Scenario: Repetido
- **WHEN** el máximo es 3 y la semana tiene 4 veces el mismo plato
- **THEN** Nutrición lo dice, sin cambiar nada
