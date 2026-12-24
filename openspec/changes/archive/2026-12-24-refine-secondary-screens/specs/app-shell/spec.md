## MODIFIED Requirements

### Requirement: Estados vacíos con siguiente paso
Las pantallas sin datos (Informes sin informes guardados, Objetivos sin objetivos, Historial sin
entrenamientos, Consejos sin consejos activos) SHALL explicar qué falta y,
cuando exista, ofrecer una acción que solo navega o abre un formulario, sin crear datos.

#### Scenario: Historial vacío
- **WHEN** no hay entrenamientos registrados
- **THEN** el historial dice que todavía no hay entrenamientos y ofrece ir a la sesión de hoy

#### Scenario: Objetivos vacíos
- **WHEN** no hay objetivos
- **THEN** la pantalla dice que elija un reto, muestra el catálogo y ofrece crear uno a medida

### Requirement: Navegación principal de cinco destinos
La app SHALL mostrar en una barra lateral cinco destinos (Hoy, Plan, Ejercicios, Objetivos y
Progreso) y Ajustes al pie, con el destino actual marcado con `aria-current="page"` y todos
visibles con su nombre entre 900 y 1440 px de ancho. Calendario MUST estar en Plan; Historial,
Medirte (evaluaciones), Informes, Consejos (recomendaciones) y Mi cuerpo (mapa de rendimiento),
en Progreso; e Importar, en Ajustes.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** se ven los cinco destinos y Ajustes con su nombre, sin scroll horizontal

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho
- **THEN** la barra se estrecha y cada destino conserva su icono y su nombre visible

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 5 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú

### Requirement: Ejercicios siempre ilustrados
Donde se liste un ejercicio o un entrenamiento (Hoy, Plan, sesión, galería, fases de objetivos,
Progreso, Historial y Consejos) la app SHALL mostrar la ilustración del ejercicio, o del primero
con series en un entrenamiento, o su nombre sobre el color de su zona si no la tiene.

#### Scenario: Ejercicio sin ilustración
- **WHEN** un ejercicio no tiene imágenes
- **THEN** se ve un bloque del color de su zona con su nombre, no un hueco vacío

#### Scenario: Movimiento reducido
- **WHEN** el sistema pide reducir el movimiento
- **THEN** la demostración muestra la posición inicial y la final sin animación

#### Scenario: Entrenamiento registrado
- **WHEN** el historial lista una sesión que empezó con press de banca
- **THEN** su tarjeta muestra la ilustración del press de banca en el color de su zona

## ADDED Requirements

### Requirement: Lo técnico, a petición
Las pantallas de Progreso, el detalle de objetivo y el alta SHALL mostrar primero la imagen, la
conclusión en lenguaje llano y la acción principal. Reglas, identificadores, filtros, fuentes,
tablas y acciones poco frecuentes SHALL quedar en secciones plegadas cuyo rótulo dice qué
contienen y que se abren con ratón y teclado. Las advertencias de salud y de "no es un
diagnóstico" MUST NOT plegarse.

#### Scenario: Consejo sin jerga a la vista
- **WHEN** el usuario abre Consejos con un estancamiento activo
- **THEN** ve la ilustración, la frase, las opciones y "No es un diagnóstico médico", y la regla `exercise-stagnation` solo al desplegar la explicación

#### Scenario: Teclado
- **WHEN** el usuario enfoca una sección plegada y pulsa Intro
- **THEN** la sección se despliega
