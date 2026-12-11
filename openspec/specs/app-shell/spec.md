# app-shell Specification

## Purpose

Navegación principal, estructura común de pantalla, Ajustes unificado y estados vacíos de Body OS, de modo que todos los módulos se alcancen y se lean igual entre 900 y 1440 px.

## Requirements

### Requirement: Navegación principal agrupada y accesible
La app SHALL mostrar la navegación principal en una barra lateral con los destinos agrupados
(Hoy: Inicio, Entrenar, Calendario; Entrenamiento: Plan, Ejercicios, Historial; Progreso:
Evaluación, Objetivos, Informes, Recomendaciones; y Ajustes al pie), con el destino actual
marcado con `aria-current="page"` y todos los destinos visibles sin scroll horizontal entre
900 y 1440 px de ancho.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** la barra lateral muestra el nombre de cada destino y el título de su grupo

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho
- **THEN** la barra lateral se pliega a iconos, cada botón conserva su nombre accesible y un tooltip, y los 11 destinos siguen visibles

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 9 fuera de un campo de texto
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
- **THEN** el historial dice que todavía no hay entrenamientos y ofrece ir a Entrenar

#### Scenario: Objetivos vacíos
- **WHEN** no hay objetivos
- **THEN** la pantalla explica qué es un objetivo y ofrece "Nuevo objetivo"

### Requirement: Aviso de entrenamiento en curso
El aviso de entrenamiento abierto SHALL mostrarse dentro del área de contenido sin alterar
la altura disponible de la barra lateral ni ocultar contenido de la pantalla.

#### Scenario: Entrenamiento abierto
- **WHEN** hay un entrenamiento en curso y el usuario está en otra pantalla
- **THEN** ve el aviso con "Continuar" encima del contenido y puede desplazarse hasta el final de la pantalla
