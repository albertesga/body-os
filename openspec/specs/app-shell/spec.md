# app-shell Specification

## Purpose

Navegación principal, estructura común de pantalla, Ajustes unificado y estados vacíos de Body OS, de modo que todos los módulos se alcancen y se lean igual entre 900 y 1440 px.

## Requirements

### Requirement: Estructura común de pantalla
Cada pantalla principal SHALL tener un único encabezado de nivel 1 (contextual: puede ser el nombre del destino o un título propio como "Rutinas de fuerza"; visible en
las pantallas de contenido; solo para lectores de pantalla en las de lienzo, como
Informes sin informe abierto) y usar los mismos márgenes y escala tipográfica.

#### Scenario: Título único por pantalla
- **WHEN** se abre cualquier destino del menú
- **THEN** la pantalla tiene exactamente un encabezado de nivel 1 con su nombre

### Requirement: Ajustes en una sola pantalla
La pantalla de Ajustes SHALL incluir la configuración de entrenamiento (unidad de peso e
incrementos) como una sección de su menú, dentro del mismo contenedor desplazable.

#### Scenario: Abrir ajustes de entrenamiento
- **WHEN** el usuario elige "Entrenamiento" en el menú de Ajustes
- **THEN** ve la unidad de peso y los incrementos dentro de la pantalla de Ajustes, con el mismo margen que el perfil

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

### Requirement: Aviso de entrenamiento en curso
El aviso de entrenamiento abierto SHALL mostrarse dentro del área de contenido sin alterar
la altura disponible de la barra lateral ni ocultar contenido de la pantalla.

#### Scenario: Entrenamiento abierto
- **WHEN** hay un entrenamiento en curso y el usuario está en otra pantalla
- **THEN** ve el aviso con "Continuar" encima del contenido y puede desplazarse hasta el final de la pantalla

### Requirement: Color por zona del cuerpo
La interfaz SHALL usar un color fijo por zona (empuje, tirón, pierna, core, movilidad y
pliometría) en ejercicios, sesiones y mapa de filtro. Donde la zona sirva para elegir (galería, filtros y ficha) MUST estar
también escrita; en el resto acompaña al nombre del ejercicio. Los textos sobre color MUST tener un contraste mínimo de 4,5:1.

#### Scenario: Contraste
- **WHEN** se comprueban los seis colores con su color de texto
- **THEN** todos superan 4,5:1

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

### Requirement: Navegación principal por módulos
La app SHALL mostrar en una barra lateral Hoy y Semana, comunes a todos los módulos; el grupo Cuerpo con
Plan, Ejercicios, Objetivos y Progreso; el grupo Comida con Recetas, Compra y Nutrición; y Ajustes al pie.
El destino actual SHALL llevar `aria-current="page"` y todos SHALL tener su nombre visible entre 900 y
1440 px. SHALL abrirse en Hoy. Calendario MUST estar en Plan, Importar en Ajustes y el resto de vistas de
Cuerpo en Progreso. Un módulo sin pantallas MUST NOT aparecer en el menú.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** se ven Hoy, Semana, los grupos Cuerpo y Comida y Ajustes con su nombre, sin scroll horizontal

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 por 640 px
- **THEN** cada destino conserva su icono y su nombre, y a los que no caben se llega desplazando la barra

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 9 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú, con Hoy en el 1 y Semana en el 2

#### Scenario: Aprender sin pantallas
- **WHEN** el módulo Aprender todavía no tiene pantallas
- **THEN** no aparece en el menú, aunque su tema se pueda usar en la semana
