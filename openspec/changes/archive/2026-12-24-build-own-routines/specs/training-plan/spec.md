## ADDED Requirements

### Requirement: Constructor de rutinas
La app SHALL ofrecer en Plan un botón "Crear rutina" que abre un constructor con la galería de
ejercicios ilustrada y la rutina a la vista. Tocar un ejercicio de la galería SHALL añadirlo con la
dosis de su tipo calculada en Rust, y tocarlo otra vez quitarlo. Las series y las repeticiones o segundos
MUST poder cambiarse con botones, sin teclado. El mismo constructor SHALL servir para editar.

#### Scenario: Crear una rutina propia
- **WHEN** el usuario pulsa "Crear rutina", toca tres ejercicios y guarda
- **THEN** la rutina aparece en "Mis rutinas" con los tres ejercicios en ese orden

#### Scenario: Mezclar tipos
- **WHEN** añade una sentadilla, un salto al cajón y un estiramiento
- **THEN** cada uno entra con su dosis: el salto sin RIR y el estiramiento en segundos

#### Scenario: Buscar por zona
- **WHEN** elige la zona "Pliometría" en el constructor
- **THEN** la galería muestra solo pliometría y la rutina que lleva no cambia

#### Scenario: Rutina vacía
- **WHEN** no ha añadido ningún ejercicio
- **THEN** no puede guardarla y ve qué falta

## MODIFIED Requirements

### Requirement: Variantes y rutinas adicionales
El usuario SHALL poder crear una variante de una rutina (copia vinculada, p. ej. "A2") y rutinas
propias desde cero, con todos sus ejercicios de una vez, o duplicando otra. Cualquier rutina SHALL poder
archivarse ("Quitar") y recuperarse en cualquier momento. Archivar MUST NOT borrar sesiones completadas,
SHALL quitar la rutina del patrón semanal y de sus sesiones futuras pendientes, y una archivada MUST NOT
editarse ni copiarse hasta recuperarla.

#### Scenario: Archivar una rutina
- **WHEN** el usuario archiva una rutina con una sesión completada y sesiones futuras del patrón
- **THEN** la sesión completada se conserva y las futuras pendientes del patrón desaparecen

#### Scenario: Variante de A
- **WHEN** el usuario crea una variante de Workout A y cambia la sentadilla por la prensa
- **THEN** existen Workout A con sentadilla y "Workout A2" con prensa, vinculada a A

#### Scenario: Quitar y deshacer
- **WHEN** el usuario quita la sesión B
- **THEN** un aviso ofrece "Deshacer" y dice que, si la recupera, tendrá que volver a ponerla en su semana

#### Scenario: Recuperar más tarde
- **WHEN** ha quitado la sesión A y después la B
- **THEN** las dos siguen en "Rutinas quitadas" y puede recuperar cualquiera

#### Scenario: Proponer de nuevo tras quitar una
- **WHEN** quitó la sesión B y pide a la app que vuelva a proponer A y B
- **THEN** se recupera la misma B con una versión nueva, no una segunda B
