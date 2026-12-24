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

### Requirement: Hoy sigue lo que haya cambiado en el día
Si los ejercicios de la sesión de hoy se cambiaron solo para ese día, Hoy SHALL mostrar esos ejercicios y su
duración estimada. Con rutinas creadas, un día sin sesión pero con otra actividad SHALL nombrarla y mostrar su dibujo si lo tiene.

#### Scenario: Sesión cambiada
- **WHEN** la sesión de hoy se cambió para llevar solo dos ejercicios
- **THEN** Hoy muestra "2 ejercicios" y esos dos dibujos

#### Scenario: Día de pádel
- **WHEN** hoy hay pádel y ninguna sesión
- **THEN** Hoy se titula "Hoy, Pádel", con su dibujo, y dice cuál es la próxima sesión
