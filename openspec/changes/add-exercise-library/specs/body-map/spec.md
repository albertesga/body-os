## MODIFIED Requirements

### Requirement: Panel lateral de detalle
Al seleccionar o enfocar una región, la app SHALL mostrar un panel lateral con nombre
anatómico, nombre común, función principal, ubicación, estado de selección, la sección de
ejercicios del músculo de la región y un espacio reservado, vacío y rotulado, para métricas.
Ninguna sección MUST mostrar datos ficticios.

#### Scenario: Detalle de región
- **WHEN** el usuario selecciona el sóleo sin ejercicios elegidos
- **THEN** el panel muestra sus datos del catálogo, "Sin ejercicios seleccionados", la cobertura "sin cubrir" y el hueco "Métricas" sin datos

#### Scenario: Músculo con selección
- **WHEN** el usuario abre el panel del pectoral superior con el press de banca como referencia y las aperturas como secundario
- **THEN** el panel muestra ambos con su rol, la cobertura "cubierto" y el acceso a la biblioteca del pectoral mayor

#### Scenario: Abrir biblioteca desde el músculo
- **WHEN** el usuario pulsa "Ver ejercicios" en el panel del bíceps braquial
- **THEN** se abre la biblioteca filtrada por bíceps braquial

## ADDED Requirements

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
