# training-guides Specification

## Purpose

Decir a quien quiere mejorar en pádel, músculo, fuerza, longevidad o flexibilidad qué hacer, con qué ejercicios y cuánto, y
dejarlo a un toque de sus rutinas y su semana, con fuentes honestas y los avisos de salud a la vista.

## Requirements

### Requirement: Guías en Plan
Plan SHALL mostrar "Recomendaciones para mejorar" con cinco guías: pádel, músculo, fuerza, longevidad y
flexibilidad. Cada una SHALL tener un dibujo, su nombre y una frase, y abrirse con un toque.

#### Scenario: Abrir la guía de pádel
- **WHEN** el usuario pulsa "Mejorar en el pádel" en Plan
- **THEN** ve lo que más cuenta y las rutinas de pádel, con los ejercicios dibujados

### Requirement: Qué ejercicios y cómo hacerlos
Cada rutina de una guía SHALL decir cuándo hacerla y cuánto dura, y mostrar cada ejercicio con su dibujo, su
dosis, su esfuerzo o carga y para qué sirve. Tocar un ejercicio SHALL abrir su ficha, con técnica y, si lo
tiene, tutorial. Entre opciones equivalentes la guía SHOULD preferir la que tiene tutorial.

#### Scenario: Ver cómo se hace
- **WHEN** el usuario pulsa un ejercicio de la guía
- **THEN** se abre su ficha y, al cerrarla, vuelve a la guía

### Requirement: Rutina de la guía en un toque
"Añadir a mis rutinas" SHALL guardar la rutina con sus ejercicios y dosis como una rutina propia, editable
como las demás, y ofrecer ponerla en la semana tipo. Si ya hay una activa con ese nombre, la guía MUST
decirlo en lugar de ofrecer añadirla.

#### Scenario: Añadir
- **WHEN** el usuario pulsa "Añadir a mis rutinas" en "Pádel: fuerza"
- **THEN** aparece en Mis rutinas y la guía ofrece "Ponerla en mi semana"

#### Scenario: Ya añadida
- **WHEN** abre la guía con esa rutina activa
- **THEN** pone "Ya está en tus rutinas" y no ofrece añadirla

#### Scenario: Quitada
- **WHEN** quitó esa rutina de Mis rutinas
- **THEN** puede volver a añadirla

### Requirement: Adaptada al perfil
Las rutinas SHALL usar solo ejercicios visibles, del nivel y con el material del perfil, eligiendo el primero
válido de cada hueco sin repetir. Si un hueco se queda vacío, la guía MUST decir qué ejercicio falta por
material o nivel. Sin perfil, MUST pedir completarlo.

#### Scenario: Solo mancuernas
- **WHEN** el perfil tiene mancuernas y nivel principiante
- **THEN** la rutina de fuerza no incluye barra ni máquinas

#### Scenario: Sin material para un hueco
- **WHEN** ningún ejercicio de un hueco se puede hacer con el material del perfil
- **THEN** la rutina sale sin él y dice cuál falta

### Requirement: Dosis con las reglas de la app
Series, repeticiones, margen y descanso SHALL salir de las reglas del resto de rutinas, con el objetivo de la guía, que
solo MAY bajar las series y el descanso. La guía de flexibilidad SHALL usar su propia tabla. Con menos de 18 años, la guía
de fuerza MUST usar los valores generales, sin cargas altas, y decirlo. Un básico sin peso que añadirle con el material del
perfil MUST usarlos también, y la guía SHALL explicarlo.

#### Scenario: Fuerza en adultos
- **WHEN** un adulto con barra abre la guía de fuerza
- **THEN** los básicos salen con 3–6 repeticiones y "≥80 % 1RM"

#### Scenario: Fuerza con 16 años
- **WHEN** el perfil tiene 16 años
- **THEN** ninguna rutina de fuerza pide "≥80 % 1RM" y la guía avisa de que usa valores generales
- **AND** no ve las recomendaciones para adultos: ve las de su edad

#### Scenario: Fuerza sin pesas
- **WHEN** un adulto que solo tiene bandas abre la guía de fuerza
- **THEN** los básicos salen con repeticiones generales, sin "≥80 % 1RM", y la guía dice por qué

### Requirement: Fuentes honestas
Cada idea SHALL llevar su fuente o la etiqueta "Criterio práctico". La cita completa y sus límites SHALL
estar a un toque. La guía de pádel MUST decir qué viene de otro deporte y lo limitados que son los ensayos en
pádel. Las guías MUST NOT prometer que previenen lesiones ni que alargan la vida.

#### Scenario: Pliometría en pádel
- **WHEN** el usuario lee la idea sobre saltos en la guía de pádel
- **THEN** ve que los estudios son sobre todo de tenistas y que en pádel solo hay un ensayo pequeño

#### Scenario: Idea sin estudio
- **WHEN** una idea no tiene una fuente verificada
- **THEN** lleva "Criterio práctico"

### Requirement: Avisos de salud a la vista
Cada guía MUST mostrar sin plegar cuándo parar y cuándo consultar a un profesional sanitario, antes de sus
rutinas.

#### Scenario: Guía de fuerza
- **WHEN** el usuario abre la guía de fuerza
- **THEN** lee el aviso sobre cargas altas antes de la primera rutina, sin abrir nada

#### Scenario: Rutina de fuerza con otro objetivo
- **WHEN** alguien con objetivo de músculo añade "Fuerza: sesión A"
- **THEN** Plan muestra también el aviso sobre cargas altas

### Requirement: Guía de flexibilidad
Plan SHALL ofrecer una quinta guía, «Ganar flexibilidad», con tres rutinas: fuerza, estiramientos, y giro y espalda. Sus dosis
SHALL salir de una tabla propia de flexibilidad. La guía MUST decir que fuerza y estiramiento dan resultados parecidos, que
hay menos pruebas para la rotación y la espalda baja, y cuándo parar.

#### Scenario: Abrir la guía
- **WHEN** el usuario pulsa «Ganar flexibilidad» en Plan
- **THEN** ve las ideas con su fuente, los avisos y las tres rutinas, que puede añadir a las suyas

#### Scenario: Dosis de estiramiento
- **WHEN** se calcula la rutina de estiramientos
- **THEN** ningún músculo pasa de 4 minutos por sesión

#### Scenario: Rutina añadida
- **WHEN** el usuario abre en Mis rutinas la dosis de un estiramiento añadido desde la guía
- **THEN** ve la fuente de la tabla de flexibilidad, no la de la dosis general
- **AND** la duración es la misma que decía la guía

#### Scenario: Jefferson curl no entra solo
- **WHEN** el usuario añade cualquiera de las tres rutinas
- **THEN** ninguna incluye el Jefferson curl
