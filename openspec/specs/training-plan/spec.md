# training-plan Specification

## Purpose

Crear y editar las rutinas del usuario: las que hace él con cualquier ejercicio (fuerza, pliometría o
movilidad) y las de fuerza de cuerpo completo que propone la app (Workout A, Workout B y variantes), con
prescripción por objetivo basada en ACSM 2026 e historial de versiones.

## Requirements

### Requirement: Generación de Workout A y Workout B
La app SHALL generar dos rutinas de cuerpo completo desde la selección actual. Workout A:
empuje horizontal, tracción vertical, dominante de rodilla, flexión de rodilla, pantorrilla
y accesorio opcional. Workout B: extensión de cadera, empuje horizontal o vertical, tracción
horizontal, extensión de rodilla, pantorrilla, hombros o brazos, y core. Cada hueco SHALL
usar primero un ejercicio seleccionado compatible (referencia > secundario > alternativa).

#### Scenario: Rutinas desde la selección
- **WHEN** el usuario tiene seleccionados press de banca (pectoral), dominada (dorsal), sentadilla trasera (cuádriceps), curl femoral (isquiotibiales) y elevación de talones (gemelo) y genera el plan
- **THEN** Workout A contiene esos cinco ejercicios con la sentadilla y el press de banca antes que el curl femoral y la elevación de talones

#### Scenario: Aviso de cribado y menores
- **WHEN** el perfil tiene objetivo de fuerza y 16 años y el usuario genera el plan
- **THEN** el plan usa los valores generales de salud sin cargas máximas y muestra un aviso para consultar a un profesional antes de usar cargas altas

#### Scenario: Ejercicio que no encaja en ningún hueco
- **WHEN** el usuario tiene seleccionado un ejercicio de antebrazo y ningún hueco lo pide
- **THEN** el ejercicio no se añade y el resumen de generación lo lista como "no usado"

### Requirement: Orden y regeneración
Los ejercicios principales MUST ir al principio de la sesión y los accesorios al final
(ACSM 2026: los ejercicios para fuerza, al inicio). Regenerar MUST NOT borrar rutinas
editadas: avisa antes y guarda el resultado como versión nueva.

#### Scenario: Regenerar tras editar
- **WHEN** el usuario editó Workout A y vuelve a generar el plan
- **THEN** se pide confirmación y, si acepta, Workout A tiene una versión nueva y la editada sigue en el historial

### Requirement: Alternativas para huecos sin selección
Si el usuario no ha elegido ejercicio para un hueco, la app SHALL proponer un ejercicio
compatible del catálogo o propio (patrón y músculo principal del hueco, equipamiento del
perfil, nivel no superior al del usuario) y lo MUST marcar como "propuesto", con hasta tres
alternativas para cambiarlo. Las propuestas MUST NOT añadirse a la selección del mapa. Si no
hay ninguno compatible, el hueco queda vacío con el motivo. El accesorio opcional de A solo se
rellena desde la selección.

#### Scenario: Hueco propuesto
- **WHEN** el usuario no ha elegido ningún ejercicio de tracción horizontal y tiene mancuernas
- **THEN** Workout B incluye un remo con mancuerna marcado "propuesto" con alternativas, y la selección del dorsal no cambia

#### Scenario: Sin equipamiento compatible
- **WHEN** ningún ejercicio de flexión de rodilla es posible con el equipamiento del perfil
- **THEN** el hueco aparece vacío con "Sin ejercicio compatible con tu equipamiento" y el resto de la rutina se genera

### Requirement: Prescripción por objetivo
Cada ejercicio generado SHALL llevar series, repeticiones o segundos, RIR objetivo, descanso
e intención de carga según el objetivo principal del perfil, cada valor con su base. Valores
verificados de ACSM 2026: fuerza ≥80 % 1RM y 2–3 series por ejercicio; hipertrofia ≥2
series por ejercicio y ~10 series semanales por grupo como referencia, no como obligación;
potencia 30–70 % 1RM con máxima velocidad intencional y lejos del fallo. Otros objetivos
usan la tabla general.

#### Scenario: Objetivo fuerza
- **WHEN** el objetivo principal es fuerza y se genera el plan
- **THEN** la sentadilla trasera lleva 2–3 series con intención "≥80 % 1RM" y la base ACSM 2026 visible

#### Scenario: Objetivo potencia
- **WHEN** el objetivo principal es potencia
- **THEN** los ejercicios principales llevan "30–70 % 1RM, máxima velocidad" con base ACSM 2026

### Requirement: Heurísticas marcadas y fallo opcional
Rangos de repeticiones, RIR y descansos MUST marcarse como "heurística sin referencia
verificada". La app MUST NOT exigir entrenar al fallo ni presentar el fallo como necesario.

#### Scenario: Sin fallo obligatorio
- **WHEN** se muestra cualquier prescripción generada
- **THEN** ningún RIR objetivo por defecto es 0 y la nota indica que el fallo es opcional

### Requirement: Personalización de rutinas
El usuario SHALL poder cambiar un ejercicio por otro, añadir y quitar ejercicios, reordenar,
y modificar series, repeticiones o duración, RIR, descanso y la duración objetivo de la
sesión. Toda edición MUST validarse en Rust (series 1–10, repeticiones 1–50, RIR 0–10,
descanso 0–600 s, duración objetivo 10–180 min, ejercicio existente). La app SHALL mostrar
la duración estimada de la sesión (heurística) y avisar si supera la duración máxima del
perfil, sin recortar nada por su cuenta.

#### Scenario: Editar y reordenar
- **WHEN** el usuario sube el press de banca a 4 series, cambia su RIR a 2 y lo mueve al primer puesto
- **THEN** la rutina guardada refleja los tres cambios tras reabrir la app

#### Scenario: Valor fuera de rango
- **WHEN** se intenta guardar 0 series
- **THEN** se rechaza con un error de validación y la rutina no cambia

#### Scenario: Sesión demasiado larga
- **WHEN** la duración estimada supera la duración máxima del perfil
- **THEN** se muestra un aviso con la estimación y la rutina se guarda igual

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

### Requirement: Historial de versiones
Cada guardado de una rutina SHALL crear una versión nueva e inmutable con fecha; las
versiones anteriores MUST poder consultarse. Una sesión marcada como completada MUST quedar
asociada a la versión que estaba vigente en la fecha de la sesión (la última creada ese día
o antes; si no hay ninguna, la primera).

#### Scenario: Versiones conservadas
- **WHEN** el usuario edita Workout A dos veces
- **THEN** el historial muestra tres versiones con su fecha y el contenido de cada una

#### Scenario: Sesión completada estable
- **WHEN** una sesión de Workout A completada el lunes y la rutina se edita el martes
- **THEN** la sesión del lunes sigue mostrando la versión del lunes

### Requirement: El plan guardado lleva sus avisos
El plan SHALL incluir, además de las rutinas, los avisos de salud, los huecos sin ejercicio con su
motivo y los ejercicios elegidos que no están en ninguna rutina, para que se vean aunque se haya
creado sin vista previa. Los avisos SHALL cubrir el objetivo del perfil y el de cada rutina activa.

#### Scenario: Plan creado al terminar el onboarding
- **WHEN** el plan se crea sin abrir la vista previa
- **THEN** Plan muestra los avisos, los huecos vacíos y los ejercicios que no tienen sitio

#### Scenario: Rutina con otro objetivo
- **WHEN** el objetivo del perfil es músculo y una rutina activa es de fuerza
- **THEN** Plan muestra el aviso sobre cargas altas, una sola vez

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
