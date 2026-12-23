# app-shell Specification

## Purpose

Navegación principal, estructura común de pantalla, Ajustes unificado y estados vacíos de Body OS, de modo que todos los módulos se alcancen y se lean igual entre 900 y 1440 px.

## Requirements

### Requirement: Navegación principal de cinco destinos
La app SHALL mostrar en una barra lateral cinco destinos (Hoy, Plan, Ejercicios, Objetivos y
Progreso) y Ajustes al pie, con el destino actual marcado con `aria-current="page"` y todos
visibles con su nombre entre 900 y 1440 px de ancho. Calendario MUST estar en Plan; Historial,
Evaluación, Informes, Recomendaciones y el mapa de rendimiento, en Progreso; e Importar, en
Ajustes.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** se ven los cinco destinos y Ajustes con su nombre, sin scroll horizontal

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho
- **THEN** la barra se estrecha y cada destino conserva su icono y su nombre visible

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Evaluación, Informes, Recomendaciones y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 5 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú

### Requirement: Estructura común de pantalla
Cada pantalla principal SHALL tener un único encabezado de nivel 1 (contextual: puede ser el nombre del destino o un título propio como "Rutinas de fuerza"; visible en
las pantallas de contenido; solo para lectores de pantalla en las de lienzo como Inicio, e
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
Las pantallas sin datos (Informes sin informe abierto, Objetivos sin objetivos, Historial sin
entrenamientos, Recomendaciones sin recomendaciones activas) SHALL explicar qué falta y,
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
La interfaz SHALL usar un color fijo por zona (empuje, tirón, pierna y core) en ejercicios,
sesiones y mapa de filtro. Donde la zona sirva para elegir (galería, filtros y ficha) MUST estar
también escrita; en el resto acompaña al nombre del ejercicio. Los textos sobre color MUST tener un contraste mínimo de 4,5:1.

#### Scenario: Contraste
- **WHEN** se comprueban los cuatro colores con su color de texto
- **THEN** todos superan 4,5:1

### Requirement: Ejercicios siempre ilustrados
Donde se liste un ejercicio (Hoy, Plan, sesión, galería y fases de objetivos) la app SHALL
mostrar su ilustración, o su nombre sobre el color de su zona si no la tiene.

#### Scenario: Ejercicio sin ilustración
- **WHEN** un ejercicio no tiene imágenes
- **THEN** se ve un bloque del color de su zona con su nombre, no un hueco vacío

#### Scenario: Movimiento reducido
- **WHEN** el sistema pide reducir el movimiento
- **THEN** la demostración muestra la posición inicial y la final sin animación
