## MODIFIED Requirements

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
