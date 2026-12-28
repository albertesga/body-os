# today-screen Specification

## Purpose

Abrir la app en lo que toca hacer hoy: la sesión con su acción principal, los avisos de salud y el
contexto mínimo de la semana, el objetivo y un consejo.

## Requirements

### Requirement: Hoy como pantalla de inicio
Con el onboarding completado, la app SHALL abrir en Hoy, que muestra la sesión que toca con su
número de ejercicios, su duración estimada, sus ejercicios ilustrados en orden y una única
acción principal.

#### Scenario: Hay sesión hoy
- **WHEN** hoy hay una sesión de fuerza pendiente
- **THEN** ve su nombre, sus ejercicios y "Empezar", que abre la sesión guiada con un clic

#### Scenario: Día libre
- **WHEN** hoy no hay sesión pendiente
- **THEN** ve que hoy descansa, cuál es la próxima sesión y cuándo, y puede adelantarla

#### Scenario: Entrenamiento abierto
- **WHEN** hay un entrenamiento en curso
- **THEN** la acción principal es "Continuar"

#### Scenario: Sin plan
- **WHEN** no hay rutinas
- **THEN** la acción principal es "Crear mi plan"

#### Scenario: Sesión hecha
- **WHEN** la sesión de hoy está completada
- **THEN** lo indica y muestra cuándo es la próxima

### Requirement: Aviso de salud antes de empezar
Los avisos de salud del plan (menores de edad, objetivos de fuerza o potencia) SHALL verse en Hoy
hasta el primer entrenamiento registrado, y siempre en Plan.

#### Scenario: Menor de edad
- **WHEN** una persona de 16 años termina el onboarding
- **THEN** Hoy muestra el aviso de consultar a un profesional antes de usar cargas altas

### Requirement: Contexto mínimo en Hoy
Bajo la sesión, Hoy SHALL mostrar las sesiones de la semana hechas y pendientes, el objetivo
activo de mayor prioridad con lo que falta y, como máximo, una recomendación. Si un bloque no
tiene datos MUST ofrecer el siguiente paso o no mostrarse, sin valores de ejemplo.

#### Scenario: Una sola recomendación
- **WHEN** hay cuatro recomendaciones activas
- **THEN** Hoy muestra la de mayor prioridad y un enlace al resto

#### Scenario: Falla un bloque
- **WHEN** no se pueden leer los objetivos
- **THEN** la sesión de hoy y "Empezar" siguen disponibles

### Requirement: Hoy con imagen antes del primer plan
Sin plan, la pantalla Hoy SHALL enseñar un clip o una ilustración de la biblioteca junto a la
acción "Crear mi plan".

#### Scenario: Sin plan
- **WHEN** el usuario abre la app sin haber creado un plan
- **THEN** ve la imagen de un ejercicio junto al botón "Crear mi plan"

### Requirement: Lo siguiente que toca
Con Comida o Aprender configurados, lo principal de Hoy SHALL ser lo primero pendiente por hora, con una única
acción: "Cocinar", "Empezar" o "Estudiar". Un entreno en curso MUST ir siempre primero, una sesión sin hora MUST ir
antes que las comidas y el estudio sin hora, al final. Una comida o un estudio cuya hora pasó hace más de dos horas
MUST dejar de ser lo principal, sin darse por hechos ni por saltados.

#### Scenario: Antes de comer
- **WHEN** son las 13:20, hay comida a las 14:00 y sesión a las 18:30
- **THEN** lo principal es la comida, con su foto y "Cocinar"

#### Scenario: Entreno en curso
- **WHEN** hay un entrenamiento abierto y una comida pendiente
- **THEN** la acción principal es "Continuar"

#### Scenario: Comida sin marcar
- **WHEN** son las 18:00 y la comida de las 14:00 sigue pendiente
- **THEN** lo principal es la sesión de las 18:30 y la comida se puede marcar en el día

#### Scenario: Comida sin configurar
- **WHEN** el usuario no ha configurado Comida
- **THEN** lo principal de Hoy es lo mismo que antes de existir Comida

#### Scenario: Hora de estudiar
- **WHEN** son las 18:50, hay Inglés a las 19:00 y cena a las 21:00
- **THEN** lo principal es Inglés, con lo que lleva la sesión, sus duraciones y "Estudiar"

#### Scenario: Solo queda estudiar
- **WHEN** el entreno y las comidas están hechos y hoy es día de estudio sin nada planificado
- **THEN** lo principal es la sesión que propone Aprender

#### Scenario: Día sin estudio
- **WHEN** hoy no es día de estudio y no hay nada más pendiente
- **THEN** Hoy no insiste en estudiar y lo ofrece como una opción más

### Requirement: El día en orden
Bajo lo principal, Hoy SHALL mostrar las comidas, el estudio y la sesión del día, o la otra actividad si no hay
sesión, en orden de hora, con su foto o ilustración y lo hecho marcado con algo más que el color, y cuánto se ha
comido frente al objetivo. Los ejercicios de la sesión SHALL seguir viéndose cuando ella es lo principal.

#### Scenario: Un día completo
- **WHEN** hay desayuno registrado, comida, sesión a las 18:30 y cena
- **THEN** se ven los cuatro en ese orden y el desayuno, marcado como hecho

#### Scenario: Día de pádel con comidas
- **WHEN** hoy hay pádel, ninguna sesión y la comida es lo siguiente
- **THEN** lo principal es la comida y el pádel se ve en el día, con su dibujo

#### Scenario: Falla Comida
- **WHEN** no se pueden leer las comidas
- **THEN** la sesión de hoy y "Empezar" siguen disponibles y se dice que faltan las comidas

#### Scenario: Falla Aprender
- **WHEN** no se puede leer el estudio
- **THEN** la sesión y las comidas siguen disponibles y se dice que falta el estudio

### Requirement: Hoy sigue lo que haya cambiado en el día
Si los ejercicios de la sesión de hoy se cambiaron solo para ese día, Hoy SHALL mostrar esos ejercicios y su
duración estimada. Con rutinas creadas, un día sin sesión pero con otra actividad SHALL nombrarla y mostrar su dibujo si lo tiene.

#### Scenario: Sesión cambiada
- **WHEN** la sesión de hoy se cambió para llevar solo dos ejercicios
- **THEN** Hoy muestra "2 ejercicios" y esos dos dibujos

#### Scenario: Día de pádel
- **WHEN** hoy hay pádel y ninguna sesión
- **THEN** Hoy se titula "Hoy, Pádel", con su dibujo, y dice cuál es la próxima sesión

### Requirement: Empezar con los otros módulos
Hasta el primer entrenamiento registrado, Hoy SHALL ofrecer poner en marcha Comida y Aprender si no lo están, después de lo
principal. MUST NOT ofrecer un módulo que ya se usa ni insistir después.

#### Scenario: Recién instalada
- **WHEN** termina el primer arranque y abre Hoy
- **THEN** además del plan puede empezar con Comida o con Aprender

#### Scenario: Solo quiere entrenar
- **WHEN** ya ha registrado un entrenamiento y no usa Comida ni Aprender
- **THEN** Hoy no los menciona

### Requirement: El estudio es el del día
Con la app abierta al pasar la medianoche, Hoy SHALL mostrar el estudio del día nuevo.

#### Scenario: Pasa la medianoche
- **WHEN** son las 00:00 y Hoy sigue abierto
- **THEN** muestra el estudio del día nuevo sin tener que volver a entrar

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

### Requirement: Aviso para preparar la semana
Hoy SHALL ofrecer preparar la semana el domingo desde las 15:00, para la siguiente, y el lunes hasta las 15:00, para la actual, mientras esa semana
esté sin nada con hora o tenga sesiones sin hora. El aviso SHALL poder descartarse hasta cerrar la app. Si la semana no se puede leer, MUST NOT mostrarse.

#### Scenario: Domingo por la tarde
- **WHEN** es domingo a las 17:00 y la semana siguiente está vacía
- **THEN** Hoy ofrece prepararla y el botón la abre

#### Scenario: Martes
- **WHEN** es martes
- **THEN** no hay aviso

#### Scenario: Ya preparada
- **WHEN** es lunes a las 9:00 y todo lo de la semana tiene hora
- **THEN** no hay aviso

#### Scenario: Ahora no
- **WHEN** pulsa «Ahora no», va a otra pantalla y vuelve a Hoy
- **THEN** el aviso no sale
