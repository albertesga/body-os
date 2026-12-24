# body-map Specification

## Purpose

Catálogo anatómico de ids estables y mapa corporal interactivo en SVG, centro visual de Body
OS, donde el usuario explora y selecciona músculos y donde se colgarán ejercicios y métricas.

## Requirements

### Requirement: Catálogo anatómico con ids estables
La app SHALL incluir un catálogo versionado de grupos musculares y regiones musculares
seleccionables. Cada región MUST tener un id kebab-case en inglés, inmutable, y nombre
anatómico, nombre común, función principal, ubicación, grupo, vistas en que aparece y capa
(superficial o profunda).

#### Scenario: Regiones incluidas
- **WHEN** se carga el catálogo
- **THEN** contiene estas regiones: pectoral mayor porción clavicular y esternocostal, dorsal ancho, trapecio superior, medio e inferior, romboides, deltoides anterior, lateral y posterior, bíceps braquial, braquial, tríceps braquial, flexores y extensores del antebrazo, recto abdominal, oblicuos, transverso abdominal, erectores espinales, glúteo mayor, glúteo medio, aductores, cuádriceps, isquiotibiales, gastrocnemio, sóleo y tibial anterior

#### Scenario: Integridad del catálogo
- **WHEN** se valida el catálogo
- **THEN** los ids son únicos y kebab-case, cada región pertenece a un grupo existente, aparece en al menos una vista y tiene todos los textos en español

#### Scenario: Id retirado
- **WHEN** una región deja de usarse
- **THEN** se marca como obsoleta y su id no se reutiliza

### Requirement: Anatomía desacoplada
Los ids de región MUST NOT depender de la ilustración, de ejercicios ni de mediciones. La
ilustración SHALL referenciar regiones por id, y añadir un músculo SHALL requerir solo una
entrada de catálogo y su geometría, sin migración de base de datos.

#### Scenario: Geometría y catálogo coherentes
- **WHEN** se comprueba la ilustración
- **THEN** cada forma interactiva apunta a un id del catálogo y cada región del catálogo tiene al menos una forma

#### Scenario: Nuevo músculo
- **WHEN** se añade una región nueva al catálogo con su geometría
- **THEN** aparece en el mapa, es seleccionable y se puede persistir sin cambiar el esquema

### Requirement: Mapa SVG interactivo con dos vistas
El mapa ("Mi cuerpo", en Progreso) SHALL mostrar el cuerpo como SVG vectorial en el área central, con
vista anterior y posterior conmutables y transición suave. Cada región MUST ser un
elemento interactivo propio, no una imagen estática.

#### Scenario: Cambio de vista
- **WHEN** el usuario pulsa "Detrás"
- **THEN** se muestra la vista posterior con sus regiones interactivas y la selección se mantiene

#### Scenario: Región bilateral
- **WHEN** el usuario selecciona el bíceps en el brazo izquierdo
- **THEN** ambos bíceps aparecen seleccionados, porque la región es una sola

### Requirement: Capa profunda
El mapa SHALL ofrecer un conmutador de capa profunda que muestre las regiones profundas
(transverso abdominal y romboides) sin ocultar la posibilidad de seleccionarlas desde la lista.

#### Scenario: Ver músculos profundos
- **WHEN** el usuario activa la capa profunda en la vista anterior
- **THEN** el transverso abdominal aparece como región seleccionable

### Requirement: Hover y tooltip
Al pasar el puntero o el foco por una región, el mapa SHALL resaltarla y mostrar un tooltip
con su nombre común y su nombre anatómico.

#### Scenario: Hover
- **WHEN** el puntero está sobre el glúteo mayor
- **THEN** la región se resalta y el tooltip muestra "Glúteo mayor" y "Gluteus maximus"

### Requirement: Selección individual y múltiple
El mapa SHALL permitir seleccionar regiones en modo individual (una a la vez) o múltiple
(añadir o quitar). El estado seleccionado MUST distinguirse visualmente del hover.

#### Scenario: Modo individual
- **WHEN** en modo individual el usuario selecciona cuádriceps y después isquiotibiales
- **THEN** solo isquiotibiales queda seleccionado

#### Scenario: Modo múltiple
- **WHEN** en modo múltiple el usuario selecciona cuádriceps e isquiotibiales
- **THEN** ambos quedan seleccionados y volver a pulsar uno lo deselecciona

#### Scenario: Añadir con modificador
- **WHEN** en modo individual el usuario pulsa con Mayús o Cmd/Ctrl sobre otra región
- **THEN** se añade a la selección sin quitar las anteriores

#### Scenario: Limpiar selección
- **WHEN** el usuario pulsa "Limpiar"
- **THEN** no queda ninguna región seleccionada

### Requirement: Navegación con teclado
Todas las regiones visibles SHALL ser accesibles con teclado: Tab y flechas mueven el foco,
Enter o Espacio alternan la selección, una tecla cambia de vista y Escape cierra el panel.
Cada región MUST exponer su nombre y su estado de selección a tecnologías de asistencia.

#### Scenario: Seleccionar con teclado
- **WHEN** el usuario enfoca el deltoides lateral con el teclado y pulsa Espacio
- **THEN** la región queda seleccionada y su estado accesible pasa a seleccionado

### Requirement: Zoom opcional
El mapa SHALL permitir acercar, alejar y restablecer el zoom sin perder nitidez ni interactividad.

#### Scenario: Zoom
- **WHEN** el usuario acerca el zoom y pulsa una región
- **THEN** la región responde igual que sin zoom

### Requirement: Panel lateral de detalle
Al seleccionar o enfocar una región, la app SHALL mostrar un panel lateral con nombre
anatómico, nombre común, función principal, ubicación, estado de selección, la sección de
ejercicios del músculo de la región y una sección de métricas con los datos de rendimiento del músculo (`muscle-performance`).
Ninguna sección MUST mostrar datos ficticios.

#### Scenario: Detalle de región
- **WHEN** el usuario selecciona el sóleo sin ejercicios elegidos
- **THEN** el panel muestra sus datos del catálogo, "Sin ejercicios seleccionados", la cobertura "sin cubrir" y en "Métricas" los estados vacíos de rendimiento

#### Scenario: Músculo con selección
- **WHEN** el usuario abre el panel del pectoral superior con el press de banca como referencia y las aperturas como secundario
- **THEN** el panel muestra ambos con su rol, la cobertura "cubierto" y el acceso a la biblioteca del pectoral mayor

#### Scenario: Abrir biblioteca desde el músculo
- **WHEN** el usuario pulsa "Ver ejercicios" en el panel del bíceps braquial
- **THEN** se abre la biblioteca filtrada por bíceps braquial

### Requirement: Selección persistente
La selección muscular SHALL guardarse en local al cambiar y restaurarse al abrir la app.
Los ids desconocidos MUST rechazarse al guardar.

#### Scenario: Reapertura
- **WHEN** el usuario selecciona dorsal ancho y romboides, cierra y vuelve a abrir la app
- **THEN** ambas regiones siguen seleccionadas

#### Scenario: Id desconocido
- **WHEN** se intenta guardar una selección con un id que no existe en el catálogo
- **THEN** se rechaza con un error de validación y la selección guardada no cambia

### Requirement: Diseño adaptable
El mapa SHALL ocupar la mayor parte del área central y adaptarse al tamaño de la ventana
manteniendo proporciones, con tema oscuro.

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho
- **THEN** el mapa sigue completo y legible y el panel lateral pasa a superponerse sin tapar el control de vista

### Requirement: Ejercicios del músculo en el panel
La sección de ejercicios del panel SHALL mostrar el ejercicio de referencia, los secundarios
y las alternativas seleccionados para el músculo, su nivel de cobertura y un acceso a su
biblioteca. Si no hay ejercicios seleccionados MUST indicarlo.

#### Scenario: Sin ejercicios
- **WHEN** el usuario abre el panel del gastrocnemio sin ejercicios elegidos
- **THEN** la sección indica "Sin ejercicios seleccionados" y ofrece "Ver ejercicios"

### Requirement: Resaltado de la participación de un ejercicio
Al seleccionar un ejercicio en la biblioteca o en el panel, el mapa SHALL resaltar las
regiones de sus músculos principales y secundarios con dos estilos distinguibles sin depender
solo del color, con una leyenda que aclare que indica participación y no activación medida.

#### Scenario: Resaltar sentadilla trasera
- **WHEN** el usuario selecciona la sentadilla trasera con barra
- **THEN** cuádriceps y glúteo mayor se resaltan como principales y aductores y erectores espinales como secundarios con otro estilo, y la leyenda lo explica

#### Scenario: Quitar resaltado
- **WHEN** el usuario cierra la ficha o pulsa Escape
- **THEN** el mapa vuelve a mostrar solo la selección muscular

### Requirement: Vista de cobertura en el mapa
El mapa SHALL ofrecer un modo de cobertura que colorea cada región según la cobertura de su
músculo (cubierto, solo secundario, sin cubrir) y se actualiza automáticamente al cambiar la
selección de ejercicios.

#### Scenario: Actualización automática
- **WHEN** el modo cobertura está activo y el usuario selecciona la dominada para el dorsal ancho
- **THEN** el dorsal ancho pasa a cubierto y el bíceps braquial a solo secundario sin recargar la pantalla

### Requirement: Capa de rendimiento
El mapa SHALL ofrecer una capa de rendimiento, activa por defecto en Progreso, con el estado de
actividad de cada región como relleno y la tendencia de fuerza como trama e icono. La leyenda
SHALL listar con texto los estados presentes en el mapa y, plegados, los siete. La capa MUST NOT
usar el número de series ni otra cantidad para tamaño, intensidad de color o grosor, y MUST decir
"Estado de tus datos, no tamaño ni activación muscular". Los estados MUST distinguirse sin
depender solo del color.

#### Scenario: Leyenda
- **WHEN** la capa de rendimiento está activa y solo hay regiones entrenadas y sin seleccionar
- **THEN** la leyenda muestra esos dos estados y el aviso sobre tamaño y activación, y al desplegar "Todos los colores" se ven sin seleccionar, seleccionado no entrenado, entrenado, evaluado, en mejora, estancado y sin datos suficientes

#### Scenario: Más series no cambian el dibujo
- **WHEN** el cuádriceps tiene 20 series en la semana y el bíceps 4, ambos "entrenado" sin tendencia
- **THEN** ambos se dibujan con el mismo estilo

#### Scenario: Refleja los datos guardados
- **WHEN** el usuario finaliza un entrenamiento con remo y vuelve a "Mi cuerpo"
- **THEN** el dorsal ancho pasa a "entrenado" sin reiniciar la app

### Requirement: Controles esenciales del mapa
A la vista el mapa SHALL ofrecer solo la vista de delante o detrás, la lista de músculos y "Más
opciones". Modo de selección, capas, zoom y limpiar SHALL estar dentro de "Más opciones", sin
perder ninguno. La lista de músculos SHALL empezar cerrada.

#### Scenario: Abrir el mapa
- **WHEN** el usuario abre "Mi cuerpo"
- **THEN** ve la figura, "Delante", "Detrás", "Músculos" y "Más opciones", sin la lista de músculos

#### Scenario: Zoom desde más opciones
- **WHEN** el usuario despliega "Más opciones" y pulsa "Acercar"
- **THEN** el mapa se amplía
