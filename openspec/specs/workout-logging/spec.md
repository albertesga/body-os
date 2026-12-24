# workout-logging Specification

## Purpose

Registrar un entrenamiento de fuerza real durante la sesión en el gimnasio: ver lo
planificado, apuntar cada serie con pocos toques, guardar de forma automática y poder
cerrar la app y continuar.

## Requirements

### Requirement: Iniciar una sesión
El usuario SHALL poder iniciar una sesión desde una sesión con rutina pendiente del calendario o como
"entrenamiento libre" sin rutina. Al iniciar desde una rutina, la sesión MUST guardar la versión de rutina
vigente y una copia de la prescripción de cada ejercicio (series, repeticiones o segundos, RIR objetivo,
descanso, intención de carga). Si los ejercicios de ese día se cambiaron, MUST usar los de ese día. Solo MUST
existir una sesión en curso a la vez.

#### Scenario: Iniciar desde el calendario
- **WHEN** el usuario abre Workout A pendiente de hoy y pulsa "Empezar"
- **THEN** se crea una sesión en curso ligada a esa entrada y a la versión vigente de Workout A, con sus ejercicios en el orden de la rutina

#### Scenario: Día cambiado
- **WHEN** la sesión A de hoy se cambió para llevar solo tres ejercicios y el usuario la empieza
- **THEN** el entrenamiento tiene esos tres ejercicios y la rutina A no cambia

#### Scenario: Segunda sesión
- **WHEN** hay una sesión en curso y el usuario intenta iniciar otra
- **THEN** se rechaza con "Ya tienes un entrenamiento en curso" y se ofrece continuarlo

### Requirement: Pantalla de entrenamiento
La pantalla SHALL mostrar nombre del entrenamiento, duración prevista, tiempo transcurrido,
progreso (series completadas / planificadas) y la lista de ejercicios. Cada ejercicio SHALL
poder expandirse y mostrar músculos implicados (principales y secundarios), series
planificadas, repeticiones o segundos objetivo, RIR objetivo, descanso y carga anterior
(último resultado del mismo ejercicio u objetivo aceptado, ver `progression-rules`).

#### Scenario: Ejercicio expandido
- **WHEN** el usuario expande el press de banca, planificado 3×8–12 a RIR 2 con 150 s, y la última vez hizo 60 kg × 10, 10, 9
- **THEN** ve pectoral como principal, tríceps y deltoides anterior como secundarios, "3 × 8–12", "RIR 2", "2:30" y "Última vez: 60 kg × 10, 10, 9"

#### Scenario: Sin historial
- **WHEN** el ejercicio nunca se ha registrado
- **THEN** muestra "Sin registros anteriores" en lugar de la carga anterior

### Requirement: Registro de series
Cada serie SHALL admitir peso, repeticiones, RIR, RPE opcional, duración, descanso, notas y
dolor o molestias opcional (0–10), con los campos según el tipo de ejercicio (por tiempo:
duración en vez de repeticiones; peso corporal: lastre opcional). Rust MUST validar: carga
0–1000 kg, reps 0–100, RIR 0–10, RPE 1–10 en pasos de 0,5, duración 1–3600 s, descanso
0–3600 s, dolor 0–10, nota ≤500 caracteres. RIR y RPE MUST guardarse sin convertirse.

#### Scenario: Valor fuera de rango
- **WHEN** el usuario introduce RIR 12
- **THEN** se rechaza con un error de validación y la serie conserva su valor anterior

#### Scenario: Dolor registrado
- **WHEN** el usuario marca dolor 6 en una serie de sentadilla
- **THEN** se guarda con la serie y se muestra "Si el dolor aparece al entrenar, para. Si persiste, consulta a un profesional sanitario", sin diagnóstico

### Requirement: Completar series y controles rápidos
Cada serie pendiente SHALL tener un botón grande "Completar serie" que la guarda como
completada con la hora en UTC. Las series pendientes SHALL rellenarse con la carga y las
repeticiones propuestas (objetivo aceptado, o última carga y repeticiones del ejercicio, o
vacío). La app SHALL ofrecer controles rápidos de ± incremento de carga del ejercicio y ±1
repetición, y el último resultado del ejercicio visible junto a la serie.

#### Scenario: Completar con un toque
- **WHEN** la serie 1 del press de banca está rellenada con 60 kg × 10 y el usuario pulsa "Completar serie"
- **THEN** la serie queda completada con 60 kg × 10, el progreso sube y arranca el descanso

#### Scenario: Control rápido
- **WHEN** el incremento de la barra es 2,5 kg y el usuario pulsa "+" sobre 60 kg
- **THEN** la serie muestra 62,5 kg

### Requirement: Temporizador de descanso
Al completar una serie, la app SHALL iniciar un temporizador con el descanso planificado,
visible en toda la pantalla, con ±15 s y saltar. En la sesión guiada, al terminar SHALL pasar
sola a la serie siguiente. Si el usuario no escribió el descanso, el
tiempo hasta completar la siguiente serie del ejercicio o saltar el temporizador SHALL
guardarse en la serie anterior. El temporizador MUST calcularse desde la hora de completado,
para seguir siendo correcto tras cerrar y reabrir la app.

#### Scenario: Descanso tras completar
- **WHEN** el usuario completa una serie de un ejercicio con 90 s de descanso
- **THEN** aparece una cuenta atrás de 1:30 y al llegar a 0 se indica "Descanso terminado"

#### Scenario: Reabrir durante el descanso
- **WHEN** el usuario cierra la app 30 s después de completar una serie con 90 s de descanso y la reabre a los 10 s
- **THEN** el temporizador muestra unos 50 s restantes

### Requirement: Editar la sesión en curso
Durante la sesión el usuario SHALL poder añadir series, eliminar series no completadas,
corregir series completadas, cambiar un ejercicio por otro (se conserva la prescripción y se
registra el ejercicio sustituido), saltar un ejercicio, añadir un ejercicio improvisado y
reordenar ejercicios. Las series completadas MUST NOT eliminarse. Un ejercicio con series
completadas MUST NOT cambiarse por otro (se salta y se añade el nuevo). Ningún cambio MUST
modificar la rutina ni sus versiones.

#### Scenario: Eliminar serie no completada
- **WHEN** el ejercicio tiene 3 series, 2 completadas, y el usuario elimina la tercera
- **THEN** quedan 2 series y el progreso planificado se ajusta

#### Scenario: Eliminar serie completada
- **WHEN** el usuario intenta eliminar una serie completada
- **THEN** se rechaza con un error y la serie se conserva

#### Scenario: Cambiar ejercicio
- **WHEN** la prensa está ocupada y el usuario cambia la sentadilla (sin series completadas) por la prensa
- **THEN** la sesión muestra la prensa con 3×8–12 a RIR 2, marcada "sustituye a sentadilla trasera", y Workout A sigue con sentadilla

#### Scenario: Improvisado y reordenar
- **WHEN** el usuario añade un curl de bíceps improvisado y lo sube al segundo puesto
- **THEN** la sesión lo muestra en segunda posición marcado "improvisado" y tras reabrir la app sigue igual

### Requirement: Guardado automático y recuperación
Cada cambio de la sesión (valores de una serie, series, ejercicios, orden, notas) SHALL
guardarse en local sin pulsar "Guardar", como mucho 1 s después de dejar de escribir y al
instante al completar una serie. Al abrir la app con una sesión en curso, la app SHALL
ofrecer continuarla con todo lo registrado.

#### Scenario: Cerrar y recuperar
- **WHEN** el usuario completa 5 series, escribe 62,5 kg en la sexta sin completarla y cierra la app
- **THEN** al reabrirla aparece "Tienes un entrenamiento a medias." y al continuar están las 5 series completadas y la sexta con 62,5 kg pendiente

### Requirement: Finalizar y cancelar
El usuario SHALL poder finalizar la sesión (pide confirmación si quedan series sin
completar) o cancelarla. Ambas MUST conservar todas las series completadas y cerrar la
sesión como registro histórico (ver `workout-history`); las series no completadas se
descartan. Finalizar SHALL marcar la entrada del calendario como completada con la versión
usada; cancelar SHALL dejarla pendiente. Un entrenamiento libre no tiene entrada de
calendario y solo aparece en el historial.

#### Scenario: Cancelar conserva lo hecho
- **WHEN** el usuario completa 4 series y cancela la sesión
- **THEN** el historial muestra la sesión "cancelada" con esas 4 series y la entrada del calendario sigue pendiente

#### Scenario: Finalizar con series pendientes
- **WHEN** quedan 2 series sin completar y el usuario pulsa "Finalizar"
- **THEN** se pide confirmación y, si acepta, la sesión queda completada sin esas 2 series

### Requirement: Unidades kg y lb
El usuario SHALL poder elegir kg o lb en ajustes y cambiarlo durante la sesión. Toda carga
MUST guardarse en kg (1 lb = 0,45359237 kg) y mostrarse en la unidad elegida, redondeada a
0,5 lb o 0,25 kg sin decimales falsos. Cambiar la unidad MUST NOT cambiar los datos
guardados.

#### Scenario: Registrar en libras
- **WHEN** la unidad es lb y el usuario registra 135 lb × 5
- **THEN** se guardan 61,235 kg (redondeo interno a gramos) y la serie se muestra como 135 lb; al cambiar a kg se muestra 61,25 kg

### Requirement: Iniciar una sesión desde una fase de objetivo
El usuario SHALL poder iniciar una sesión libre desde una fase de un objetivo: la sesión
MUST tener los ejercicios de apoyo de la fase añadidos en orden, con su pauta copiada como
prescripción, y respetar la regla de una sola sesión en curso.

#### Scenario: Entrenar una fase
- **WHEN** el usuario pulsa "Entrenar esta fase" en una fase con apoyos remo invertido y colgado activo
- **THEN** se crea una sesión libre de hoy con esos dos ejercicios en ese orden y su pauta como objetivo

#### Scenario: Fase sin apoyos
- **WHEN** la fase no tiene ejercicios de apoyo de la biblioteca
- **THEN** el botón no aparece y el comando, si se llama, devuelve un error de validación

### Requirement: La serie hecha propone la siguiente
Sin objetivo aceptado, al completar o corregir una serie de trabajo sus valores SHALL pasar a las
series siguientes del ejercicio que el usuario no haya cambiado.

#### Scenario: La serie hecha se propone en las siguientes
- **WHEN** las tres series vienen con 60 kg, el usuario cambia la tercera a 50 kg y completa la primera con 62,5 kg
- **THEN** la segunda pasa a 62,5 kg y la tercera sigue en 50 kg
