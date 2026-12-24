# training-guides Specification

## Purpose

Decir a quien quiere mejorar en pádel, músculo, fuerza o longevidad qué hacer, con qué ejercicios y cuánto, y
dejarlo a un toque de sus rutinas y su semana, con fuentes honestas y los avisos de salud a la vista.

## Requirements

### Requirement: Cuatro guías en Plan
Plan SHALL mostrar "Recomendaciones para mejorar" con cuatro guías: pádel, músculo, fuerza y longevidad. Cada
una SHALL tener un dibujo, su nombre y una frase, y abrirse con un toque.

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
Series, repeticiones, margen y descanso SHALL salir de las mismas reglas que el resto de rutinas, con el
objetivo de la guía. La guía solo MAY bajar las series y el descanso. Con menos de 18 años, la guía de fuerza
MUST usar los valores generales, sin cargas altas, y decirlo. Un básico al que no se puede añadir peso con el
material del perfil MUST usar también los valores generales, y la guía SHALL explicarlo.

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
