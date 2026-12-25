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
La pantalla de Ajustes SHALL reunir sus secciones en un menú agrupado: tu perfil, Cuerpo, Comida y estudio, y la app. SHALL
incluir la configuración de entrenamiento (unidad de peso e incrementos) como una sección de su menú, dentro del
mismo contenedor desplazable.

#### Scenario: Abrir ajustes de entrenamiento
- **WHEN** el usuario elige "Entrenamiento" en el menú de Ajustes
- **THEN** ve la unidad de peso y los incrementos dentro de la pantalla de Ajustes, con el mismo margen que el perfil

#### Scenario: Encontrar una sección
- **WHEN** abre Ajustes
- **THEN** Equipamiento, Objetivos, Disponibilidad y Entrenamiento están bajo Cuerpo, y Comida y Aprender en su grupo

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

### Requirement: Menú de los tres módulos
La app SHALL mostrar en una barra lateral Hoy y Semana, comunes a todos; los grupos Cuerpo (Plan, Ejercicios,
Objetivos, Progreso), Comida (Recetas, Compra, Nutrición) y Aprender (Camino, Practicar, Biblioteca, Avance); y
Ajustes al pie. SHALL abrirse en Hoy. El destino actual SHALL llevar `aria-current="page"` y todos SHALL tener su
nombre visible entre 900 y 1440 px. Calendario MUST estar en Plan e Importar en Ajustes.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 por 900 px
- **THEN** se ven Hoy, Semana, los tres grupos y Ajustes con su nombre, sin desplazar la barra

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 por 640 px
- **THEN** cada destino conserva su icono y su nombre, y a los que no caben se llega desplazando la barra

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 9 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú, con Hoy en el 1 y Semana en el 2

### Requirement: Un fallo no deja la app en blanco
Si una pantalla falla al mostrarse, la app SHALL decirlo en su sitio, sin detalles internos, y ofrecer volver a intentarlo e ir
a Hoy. El menú MUST seguir funcionando.

#### Scenario: Pantalla que falla
- **WHEN** Progreso falla al mostrarse
- **THEN** el menú sigue ahí, se lee qué ha pasado y se puede reintentar o ir a otra pantalla

### Requirement: Solo cuenta la última petición
Cuando el usuario cambia de semana, filtro o ejercicio antes de que llegue la respuesta anterior, la pantalla MUST mostrar la
de lo último que pidió.

#### Scenario: Pasar semanas deprisa
- **WHEN** pulsa dos veces la semana siguiente y la primera respuesta llega la última
- **THEN** ve la segunda semana

#### Scenario: Doble clic en cargar más
- **WHEN** pulsa dos veces seguidas "Cargar más" en el historial
- **THEN** ningún entrenamiento sale repetido

### Requirement: Los estilos de un módulo no cambian otro
Una clase con estilo propio en Comida o Aprender MUST NOT coincidir con otra de Cuerpo, salvo las compartidas a propósito.

#### Scenario: Detalle de un objetivo
- **WHEN** abre un objetivo o crea uno a su medida
- **THEN** la pantalla usa todo su ancho y sus botones no llevan el borde de las metas de Aprender

#### Scenario: Clase repetida
- **WHEN** una hoja de Aprender define una clase que ya usa Cuerpo
- **THEN** un test falla y dice cuál

### Requirement: La ventana cabe en la pantalla
Al abrirse, la ventana MUST NOT ser mayor que la zona libre de la pantalla, descontando la barra de menús, el Dock o la barra de tareas y su
propia barra de título. Si la pantalla es más grande, SHALL abrirse a 1440 × 900.

#### Scenario: Pantalla de portátil
- **WHEN** la app se abre en una pantalla donde no caben 900 px de alto
- **THEN** la ventana se abre más baja y el pie de cualquier pantalla queda a la vista

### Requirement: Terminar sin buscar el botón
En un formulario más alto que la ventana, el botón que lo guarda SHALL quedarse a la vista mientras se rellena, sin tener que bajar hasta el final.

#### Scenario: Apuntar una comida en una ventana baja
- **WHEN** abre «Apuntar algo», elige una receta y la ventana mide 612 px de alto
- **THEN** ve «Apuntarlo» sin desplazarse

#### Scenario: Nueva isla
- **WHEN** crea una isla en la Semana en un portátil
- **THEN** ve «Guardar» en el panel sin desplazarlo

### Requirement: Informes con sus acciones arriba
En un informe de Comida o de Cuerpo, guardarlo en un fichero y elegir otro periodo SHALL ir antes del contenido del informe.

#### Scenario: Guardar el informe de la semana
- **WHEN** abre Nutrición, Informes, en un portátil
- **THEN** ve «Guardar en PDF» sin bajar hasta el final del informe

### Requirement: Saber qué ha pasado al guardar
Lo que salió mal, o que ya está guardado, SHALL decirse junto al botón que guarda, en la parte que siempre está a la vista. Si el problema es de un
campo, la app SHALL llevar la vista hasta él. Un campo con el foco MUST NOT quedar tapado por el pie.

#### Scenario: Guardar los ajustes desde arriba
- **WHEN** cambia una respuesta de los ajustes de Comida y pulsa «Guardar cambios» sin bajar
- **THEN** ve «Cambios guardados.» junto al botón

#### Scenario: Falta un campo que no se ve
- **WHEN** guarda un ejercicio propio sin nombre desde el final del formulario
- **THEN** la vista y el foco van al nombre, con lo que falta escrito debajo

### Requirement: Ajustes de un módulo por apartados
Los ajustes de Comida y de Aprender SHALL repartirse en apartados con nombre, uno a la vista cada vez. Cambiar de apartado MUST NOT perder lo que se
estaba escribiendo en otro.

#### Scenario: Llegar a los datos
- **WHEN** abre Ajustes, Comida y elige «Datos»
- **THEN** ve importar, exportar y las copias sin pasar por los gustos ni por el reparto

#### Scenario: Volver a lo que escribía
- **WHEN** cambia su energía diaria sin guardar, mira «Gustos» y vuelve
- **THEN** la cantidad que escribió sigue ahí
