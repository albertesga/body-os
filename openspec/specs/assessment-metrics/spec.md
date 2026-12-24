# assessment-metrics Specification

## Purpose

Ofrecer una biblioteca de métricas de evaluación por categorías, con ficha completa,
clase de evidencia honesta, datos de fiabilidad con su fuente y estado de verificación,
y métricas propias versionadas.

## Requirements

### Requirement: Catálogo de métricas por categorías
La app SHALL incluir un catálogo versionado de métricas de evaluación agrupado en ocho
categorías: fuerza y resistencia muscular, potencia y saltos, velocidad y agilidad,
capacidad cardiovascular, movilidad, equilibrio y coordinación, composición
corporal y habilidades y calistenia, con al menos todas las pruebas listadas en el
prompt 5. Cada métrica MUST tener un `metric_id` kebab-case en inglés e inmutable.

#### Scenario: Pruebas del prompt presentes
- **WHEN** se carga el catálogo
- **THEN** contiene press banca, dominadas, fondos, prensa, hip thrust, prensión manual, dead hang, plancha, plancha lateral, Sorensen, CMJ, squat jump, salto horizontal, salto unilateral, salto lateral, lanzamiento de balón medicinal, 5, 10, 20 y 30 m, T-test, 5-0-5, VO2max de laboratorio y de wearable, Cooper, 6 minutos marcha, FC de reposo, recuperación cardiaca, knee-to-wall, rotación de cadera, movilidad de hombro, rotación torácica, progresión de puente, peso, cintura, masa grasa estimada y masa libre de grasa estimada

#### Scenario: Navegar por categoría
- **WHEN** el usuario abre la biblioteca y elige "Potencia y saltos"
- **THEN** ve CMJ, squat jump, salto horizontal, salto unilateral, salto lateral y lanzamiento de balón medicinal

#### Scenario: Categoría sin pruebas del prompt
- **WHEN** el usuario abre "Equilibrio y coordinación" o "Habilidades y calistenia" sin pruebas de catálogo
- **THEN** ve la categoría vacía con la opción de crear una métrica propia

#### Scenario: Ids estables
- **WHEN** se publica una versión nueva del catálogo
- **THEN** ningún `metric_id` existente cambia ni desaparece; las retiradas se marcan como obsoletas

### Requirement: Ficha completa de la métrica
Cada métrica SHALL mostrar los campos del prompt (nombre, categoría, descripción, unidad,
protocolo, método, material, frecuencia, calentamiento, intentos, descansos, puntuación,
limitaciones, evidencia y fuentes) más sentido de mejora, si se mide por lado e intensidad
(máximo, submáximo o no fatigante). Un campo sin contenido verificado MUST mostrarse como
"sin dato verificado", nunca con un valor inventado. La frecuencia MUST etiquetarse como
"por defecto de la app".

#### Scenario: Ficha de salto con contramovimiento
- **WHEN** el usuario abre la ficha de CMJ
- **THEN** ve unidad cm, 3 intentos válidos, puntuación "mejor y media", intensidad "máximo" y la fuente Markovic et al. 2004 con etiqueta V

#### Scenario: Campo sin dato
- **WHEN** una ficha no tiene ICC verificado
- **THEN** el ICC aparece como "sin dato verificado" y no como 0 ni vacío sin explicación

### Requirement: Clase de evidencia
Cada métrica SHALL tener exactamente una clase: **validada** (protocolo con datos de
fiabilidad o validez publicados y leídos en una fuente V, o medición de referencia como el
VO2max de laboratorio), **estimación** (valor derivado de un modelo:
VO2max de wearable, masa grasa, masa libre de grasa, e1RM) o **personal** (sin validación
publicada o creada por el usuario). La clase MUST mostrarse en la lista, la ficha, el
registro y las comparaciones con texto, no solo color.

#### Scenario: VO2max de wearable
- **WHEN** el usuario ve "VO2max de wearable"
- **THEN** aparece como "estimación" con la limitación de error individual alto (Molina-Garcia et al. 2022, V)

#### Scenario: Filtrar por clase
- **WHEN** el usuario filtra por "validada"
- **THEN** solo ve métricas validadas

### Requirement: Calidad de la medición con fuente
Para cada métrica la app SHALL poder almacenar cero o más datos de fiabilidad, cada uno con
estadístico (error típico, CV %, ICC, SEM o MDC95), valor puntual o rango, unidad,
población, protocolo del estudio, fuente y estado de verificación (V o C). Un dato MUST NOT
añadirse sin fuente. Un dato con fuente C MUST NOT mostrarse como verificado ni usarse en
la comparación con el error de medición.

#### Scenario: Rango de CV
- **WHEN** la ficha de CMJ muestra el CV de Markovic et al. 2004
- **THEN** aparece como rango 2,4–4,6 % "para el conjunto de saltos del estudio", con población y etiqueta V

#### Scenario: Validación del catálogo
- **WHEN** el catálogo contiene un dato de fiabilidad sin `source_id` o con un `source_id` inexistente
- **THEN** los tests del catálogo fallan

### Requirement: Fuentes con estado de verificación
Las fuentes SHALL vivir en un archivo versionado con autores, título, revista o editorial,
año, volumen, páginas, DOI o PMID cuando existan, URL, estado (V verificada online con
fecha, C pendiente) y nota de qué se comprobó. La app MUST mostrar el estado junto a la cita.

#### Scenario: Fuente pendiente
- **WHEN** una ficha cita una fuente C
- **THEN** la cita aparece como "pendiente de verificar" y sus datos numéricos no se muestran

### Requirement: Métricas propias
El usuario SHALL poder crear, editar y archivar métricas propias con nombre, categoría,
unidad (de una lista cerrada de unidades SI y recuentos), sentido de mejora, si se mide por
lado, intensidad, protocolo y notas. Una métrica propia MUST ser siempre de clase
"personal" y MUST NOT tener datos de fiabilidad. Archivar MUST NOT borrar sus resultados.
Editar el protocolo MUST guardar una versión nueva y los resultados anteriores conservan la
versión con la que se midieron.

#### Scenario: Crear prueba propia
- **WHEN** el usuario crea "Muscle-up estricto", categoría H, unidad repeticiones, más es mejor
- **THEN** aparece en la categoría H como "personal" y se puede registrar

#### Scenario: Archivar con resultados
- **WHEN** el usuario archiva una métrica propia con 4 resultados
- **THEN** la métrica deja de ofrecerse para registrar y los 4 resultados siguen visibles en su historial

### Requirement: Entrada visual a las evaluaciones
La pantalla "Medirte" SHALL mostrar primero las métricas con resultados, con su último valor, su
clase de evidencia y su fecha, y después las ocho categorías como tarjetas ilustradas. Elegir una categoría SHALL mostrar
sus pruebas con clase de evidencia e intensidad. Los filtros y "Comparar meses" SHALL seguir
disponibles en segundo plano. Si los últimos valores no se pueden leer, las categorías MUST
funcionar igual.

#### Scenario: Primera visita
- **WHEN** el usuario no tiene ningún resultado
- **THEN** ve las ocho categorías ilustradas y una frase que invita a empezar por peso y cintura

#### Scenario: Último valor
- **WHEN** el usuario registró 74 kg de peso el 9 de diciembre
- **THEN** "Peso" aparece arriba con 74 kg, su clase de evidencia y su fecha, y al pulsarlo se abre su ficha

#### Scenario: Elegir categoría
- **WHEN** el usuario pulsa "Potencia y saltos"
- **THEN** ve sus pruebas con su clase de evidencia y puede volver a las categorías
