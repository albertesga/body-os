## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: La serie hecha propone la siguiente
Sin objetivo aceptado, al completar o corregir una serie de trabajo sus valores SHALL pasar a las
series siguientes del ejercicio que el usuario no haya cambiado.

#### Scenario: La serie hecha se propone en las siguientes
- **WHEN** las tres series vienen con 60 kg, el usuario cambia la tercera a 50 kg y completa la primera con 62,5 kg
- **THEN** la segunda pasa a 62,5 kg y la tercera sigue en 50 kg
