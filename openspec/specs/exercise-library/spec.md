# exercise-library Specification

## Purpose

Catálogo de ejercicios de Body OS, versionado y con fuentes, más los ejercicios propios del
usuario: fichas, participación muscular, prescripción orientativa, búsqueda y filtros.

## Requirements

### Requirement: Catálogo inicial versionado
La app SHALL incluir un catálogo de ejercicios versionado con ejercicios para pectoral,
espalda, hombros, bíceps, tríceps, antebrazos, abdominales, core, glúteos, cuádriceps,
isquiotibiales, aductores, abductores, gemelos y tibial anterior, que use barra, mancuernas,
máquinas, poleas, peso corporal, kettlebells y bandas. Cada ejercicio MUST tener un id
kebab-case en inglés inmutable que no empiece por `custom-`.

#### Scenario: Cobertura de grupos
- **WHEN** se carga el catálogo
- **THEN** cada uno de los 14 grupos del enunciado tiene al menos 3 ejercicios en los que uno de sus músculos es principal

#### Scenario: Cobertura de equipamiento
- **WHEN** se carga el catálogo
- **THEN** hay al menos un ejercicio con cada equipamiento: barra, mancuernas, máquina, polea, peso corporal, kettlebell y banda

#### Scenario: Integridad
- **WHEN** se valida el catálogo
- **THEN** los ids son únicos, los músculos, patrones, equipamientos y niveles pertenecen a sus vocabularios cerrados, y toda progresión, regresión o variante apunta a un id existente

#### Scenario: Ejercicio retirado
- **WHEN** un ejercicio deja de recomendarse
- **THEN** se marca como obsoleto con su sustituto, su id no se reutiliza y las selecciones y el historial que lo usan siguen mostrándolo

### Requirement: Ficha de ejercicio
Cada ejercicio SHALL tener nombre en español e inglés, descripción, técnica en pasos breves,
requisitos técnicos, patrón de movimiento, equipamiento, dificultad (principiante,
intermedio, avanzado), músculos con su participación y función en el ejercicio,
progresiones, regresiones, variantes y fuente. Si no hay fuente verificada, la ficha MUST
indicarlo en vez de inventar una.

#### Scenario: Ficha completa
- **WHEN** el usuario abre la ficha del press de banca con barra
- **THEN** ve imagen, nombre, músculos implicados por participación, descripción, técnica, equipamiento, dificultad, rangos de repeticiones, variantes, progresiones, regresiones y fuente

#### Scenario: Sin fuente verificada
- **WHEN** un ejercicio no tiene fuente verificada
- **THEN** la ficha muestra "Sin fuente verificada" y no muestra ninguna cita

### Requirement: Participación muscular sin pseudoprecisión
Cada músculo de un ejercicio SHALL clasificarse como principal, secundario o estabilizador,
con una frase sobre su función. La app MUST NOT mostrar porcentajes de activación EMG,
puntuaciones de activación ni rankings de "mejor ejercicio", y SHALL explicar que la
participación es una clasificación funcional, no una medida de activación.

#### Scenario: Aviso de participación
- **WHEN** el usuario consulta los músculos de un ejercicio
- **THEN** ve los tres grupos de participación y un aviso de que no es una medida de activación EMG

#### Scenario: Al menos un principal
- **WHEN** se valida un ejercicio del catálogo o propio
- **THEN** tiene al menos un músculo principal y ningún músculo aparece en dos participaciones a la vez

### Requirement: Prescripción orientativa
La ficha SHALL mostrar series, repeticiones y RIR orientativos según el objetivo principal del
perfil y el tipo de ejercicio, cada valor con su base: una referencia verificada de las
skills (ACSM 2026, Refalo 2023) o la etiqueta "heurística sin referencia verificada". Los
valores MUST presentarse como orientativos y no obligatorios.

#### Scenario: Objetivo hipertrofia
- **WHEN** el objetivo principal es hipertrofia y el usuario abre un ejercicio de aislamiento
- **THEN** ve rangos de series, repeticiones y RIR con su base y la nota de que el fallo muscular es opcional

#### Scenario: Objetivo sin prescripción específica
- **WHEN** el objetivo principal no tiene tabla propia (por ejemplo, agilidad)
- **THEN** la ficha muestra la prescripción general de salud y lo indica

#### Scenario: Ejercicio isométrico
- **WHEN** el ejercicio se mide por tiempo, como la plancha
- **THEN** la prescripción se expresa en segundos y no en repeticiones

### Requirement: Imagen demostrativa propia
Cada ficha SHALL mostrar una imagen generada por la app: el cuerpo con los músculos
principales y secundarios resaltados de forma distinguible y un pictograma del patrón de
movimiento. Las imágenes y clips de terceros MUST ir empaquetados con la app, con atribución por
archivo y licencia compatible: CC0, CC BY 4.0 o CC BY-SA 4.0 en imágenes y clips, y además CC BY 3.0 en
clips. La ficha MUST NOT cargar contenido remoto salvo el tutorial que pide el usuario.

#### Scenario: Imagen del ejercicio
- **WHEN** se muestra la ficha de la sentadilla goblet
- **THEN** la imagen resalta cuádriceps y glúteo mayor como principales y aductores como secundario con estilos distintos

#### Scenario: Licencia no permitida
- **WHEN** el catálogo declara una imagen con una licencia fuera de la lista permitida
- **THEN** la validación del catálogo falla

### Requirement: Ejercicios personalizados
El usuario SHALL poder crear, editar y archivar ejercicios propios con nombre, patrón,
equipamiento, dificultad, músculos por participación y notas opcionales, partiendo de cero o
de un ejercicio del catálogo. Los ejercicios propios MUST guardarse separados del catálogo,
con id `custom-…`, y MUST NOT modificarse ni borrarse al actualizar el catálogo.

#### Scenario: Crear ejercicio propio
- **WHEN** el usuario crea "Press en máquina del gimnasio X" con pectoral mayor como principal
- **THEN** aparece en la biblioteca del pectoral marcado como propio y persiste tras reabrir la app

#### Scenario: Validación
- **WHEN** el usuario guarda un ejercicio propio sin nombre o sin músculo principal
- **THEN** se rechaza con un error de validación por campo y no se guarda nada

#### Scenario: Actualización del catálogo
- **WHEN** una versión nueva de la app trae un catálogo distinto
- **THEN** los ejercicios propios, sus selecciones y sus favoritos siguen intactos

#### Scenario: Archivar
- **WHEN** el usuario archiva un ejercicio propio que tiene historial de selección
- **THEN** deja de aparecer en la biblioteca, el historial lo sigue mostrando y puede restaurarse

### Requirement: Búsqueda y filtros
La biblioteca SHALL permitir buscar por nombre en español o inglés sin distinguir mayúsculas
ni tildes y filtrar, combinando filtros, por músculo, participación, patrón de movimiento,
equipamiento, dificultad, favoritos, ejercicios propios y "solo mi equipamiento" del perfil.

#### Scenario: Búsqueda sin tildes
- **WHEN** el usuario escribe "biceps"
- **THEN** aparecen los ejercicios cuyo nombre contiene "bíceps" o "biceps"

#### Scenario: Filtros combinados
- **WHEN** el usuario filtra por cuádriceps como principal y equipamiento kettlebell
- **THEN** solo aparecen ejercicios con cuádriceps principal que usan kettlebell

#### Scenario: Solo mi equipamiento
- **WHEN** el perfil tiene solo mancuernas y peso corporal y el filtro está activo
- **THEN** no aparecen ejercicios que requieran barra, máquina, polea, kettlebell o banda

#### Scenario: Sin resultados
- **WHEN** ningún ejercicio cumple los filtros
- **THEN** se muestra un estado vacío con la opción de limpiar filtros o crear un ejercicio propio

### Requirement: Historial de rendimiento en la ficha
La ficha SHALL mostrar a la vista "Tu marca": la mejor marca del ejercicio con su fecha, un botón para
apuntar otra y, con dos registros o más, su evolución. Mientras no haya registros SHALL ofrecer
apuntar la primera. La sección MUST NOT mostrar datos ficticios.

#### Scenario: Sin registros
- **WHEN** el usuario abre la ficha de un ejercicio sin registros
- **THEN** la sección "Tu marca" indica que aún no hay ninguna y ofrece apuntarla

#### Scenario: Con registros
- **WHEN** el ejercicio tiene entrenamientos o marcas
- **THEN** la ficha muestra la mejor marca con su fecha y el gráfico de su evolución

### Requirement: Imágenes de ejecución en la ficha
Cuando una ficha del catálogo tenga imágenes de ejecución, la ficha SHALL mostrar la posición
inicial y, si existe, la final (o una sola imagen de ejecución), con su pie, junto a los pasos
de técnica y requisitos. Si la
imagen representa una variante parecida, SHALL avisarlo con la nota del catálogo. Sin imágenes,
la ficha SHALL mostrar solo la figura propia.

#### Scenario: Ficha con inicio y final
- **WHEN** se abre la ficha del press de banca con barra
- **THEN** se ven "Posición inicial" y "Posición final", la atribución "Everkinetic · CC BY-SA 4.0" y los pasos de técnica

#### Scenario: Variante parecida
- **WHEN** la imagen de una ficha está marcada como `similar`
- **THEN** la ficha muestra "Imagen de una variante parecida" con la nota

#### Scenario: Sin imagen
- **WHEN** se abre la ficha de un ejercicio propio, que no tiene imágenes
- **THEN** no hay bloque de imágenes y se muestra la figura propia

### Requirement: Metadatos de imagen en el catálogo
Cada imagen del catálogo SHALL declarar archivo, papel (`start`, `end` o `single`), coincidencia
(`exact` o `similar`) y atribución (autor, nombre y URL https de la fuente, licencia, URL de la
licencia y cambios hechos). El archivo MUST existir en `data/exercises/media/` y los papeles
MUST formar `single`, `start` o `start` + `end`. Las imágenes `similar` MUST llevar nota.

#### Scenario: Archivo ausente
- **WHEN** una entrada `media` apunta a un archivo que no existe
- **THEN** el test del catálogo falla

#### Scenario: Tamaño acotado
- **WHEN** se suman las imágenes de `data/exercises/media/`, sin los clips
- **THEN** el total no supera 5 MB

### Requirement: Catálogo ampliado
El catálogo SHALL incluir al menos 150 ejercicios, conservar todos los ids publicados antes y
tener en cada ejercicio nuevo ilustración con licencia, técnica, músculos y al menos una
alternativa más fácil o equivalente.

#### Scenario: Ids conservados
- **WHEN** se compara con la lista de los 116 ids anteriores
- **THEN** todos siguen presentes

#### Scenario: Ejercicio nuevo completo
- **WHEN** se valida un ejercicio añadido en esta versión
- **THEN** tiene al menos una imagen y una variante o regresión existente

### Requirement: Propuestas automáticas prudentes
La app MUST NOT proponer por su cuenta, ni en el plan ni entre las alternativas para subir el
volumen, los ejercicios nuevos de potencia o alta exigencia; el usuario puede elegirlos.

#### Scenario: Plan de un principiante
- **WHEN** un principiante sin selección genera su plan
- **THEN** no aparece ningún ejercicio de nivel avanzado añadido en esta versión

#### Scenario: Cambiar de ejercicio en la sesión
- **WHEN** el usuario pide cambiar el press militar
- **THEN** los ejercicios de alta exigencia salen al final de la lista

#### Scenario: Alternativas de volumen
- **WHEN** a un músculo le faltan series y el usuario no ha elegido burpees
- **THEN** las alternativas sugeridas no incluyen burpees

### Requirement: Ejercicios del plan primero
Sin filtros activos, la galería SHALL empezar con los ejercicios de las rutinas activas del
usuario, sin repetirlos, y seguir con el resto. Al filtrar o buscar SHALL mostrarse una sola lista.
Si el plan no se puede leer o no tiene ejercicios, la galería MUST mostrarse sin esa sección.

#### Scenario: Con plan
- **WHEN** el usuario tiene una rutina con press de banca y dominada y abre Ejercicios
- **THEN** "En tu plan" muestra esos dos primero y el resto aparece debajo sin repetirlos

#### Scenario: Buscar
- **WHEN** el usuario escribe "sentadilla"
- **THEN** ve una sola lista con los resultados

### Requirement: Movilidad y pliometría en la biblioteca
El catálogo SHALL incluir al menos 35 ejercicios de tipo `mobility` y 29 de tipo `plyometric`. Cada uno
MUST tener ilustración, técnica, tutorial de vídeo y al menos dos consejos. La pliometría MUST indicar
qué hay que dominar antes y MUST NOT proponerse sin que el usuario la elija. Añadir una rutina de una guía
cuenta como elegir sus ejercicios.

#### Scenario: Ficha de movilidad completa
- **WHEN** se valida un ejercicio de movilidad del catálogo
- **THEN** tiene imagen, tutorial, técnica y dos consejos o más

#### Scenario: Plan automático sin saltos
- **WHEN** la app genera un plan o sugiere ejercicios para subir el volumen
- **THEN** no propone ejercicios de movilidad ni de pliometría que el usuario no haya elegido

#### Scenario: Saltos desde una guía
- **WHEN** el usuario añade "Pádel: saltos y pies rápidos" desde su guía
- **THEN** la rutina incluye los saltos, y el plan automático sigue sin proponerlos

### Requirement: Zonas de movilidad y pliometría
La galería SHALL ofrecer seis zonas: empuje, tirón, pierna, core, movilidad y pliometría, cada una con
su color y texto con contraste AA. El tipo del ejercicio MUST decidir las dos últimas; el resto sigue
el patrón de movimiento.

#### Scenario: Filtrar movilidad
- **WHEN** el usuario pulsa "Movilidad"
- **THEN** ve solo los ejercicios de movilidad, sea cual sea el músculo

#### Scenario: Lanzamiento de balón
- **WHEN** el usuario pulsa "Pliometría"
- **THEN** aparecen los saltos, los desplazamientos y los lanzamientos de balón medicinal

### Requirement: Consejos en la ficha
La ficha SHALL mostrar los consejos del ejercicio a la vista, junto a la técnica y sin desplegar nada.
Si un ejercicio no tiene consejos, el bloque MUST NOT aparecer.

#### Scenario: Ver consejos
- **WHEN** el usuario abre "Salto al cajón"
- **THEN** ve sus consejos debajo de los pasos

### Requirement: Dosis de movilidad y pliometría
La prescripción orientativa SHALL tener tabla propia para movilidad y pliometría, sin RIR y en segundos
o repeticiones según cómo se registre el ejercicio. En pliometría, repeticiones por series MUST NOT
pasar de 24 por defecto y la nota MUST decir que se para al saltar menos. Cada valor MUST llevar su base. En un ejercicio
marcado para ganar flexibilidad, la ficha SHALL decir que esta es la dosis general y que para ese fin hay otra.

#### Scenario: Estiramiento por tiempo
- **WHEN** el usuario mira la dosis general de un estiramiento que se mide en segundos
- **THEN** ve series y segundos, con un máximo de 60 s en total por ejercicio, y no ve RIR ni repeticiones

#### Scenario: Salto por repeticiones
- **WHEN** se calcula la dosis de un salto medido en repeticiones
- **THEN** el máximo de repeticiones por el número de series no pasa de 24

#### Scenario: Añadir un salto o un estiramiento a una rutina
- **WHEN** el usuario añade a una rutina un salto o un estiramiento
- **THEN** entra con la dosis de su tipo, no con la de un ejercicio de fuerza

### Requirement: Dibujos propios identificados
Una ilustración hecha por el proyecto SHALL llevar la misma atribución completa que las demás, con
"Body OS" como autor y la licencia de la carpeta, y MUST poder regenerarse con un script del repositorio.

#### Scenario: Créditos
- **WHEN** el usuario abre los créditos de imágenes
- **THEN** los dibujos propios aparecen con autor y licencia

### Requirement: Hazlo bien
La ficha de cada ejercicio de tipo `plyometric` y de cada ejercicio usado en la guía de pádel SHALL
mostrar a la vista, sin desplegar nada, dos o tres errores típicos con su corrección, cómo saber que
sale bien y cuándo subir de nivel. Los ejercicios con un uso claro en la pista SHALL decirlo. Los textos
MUST NOT prometer que evitan lesiones ni sustituir a un profesional. Si un ejercicio no tiene estos
datos, el bloque MUST NOT aparecer.

#### Scenario: Ficha de un salto
- **WHEN** el usuario abre "Salto lateral con parada"
- **THEN** ve "Hazlo bien" con los errores y su corrección, la señal de que sale bien, cuándo avanzar y para qué sirve en la pista

#### Scenario: Ejercicio de la guía de pádel
- **WHEN** se validan los ejercicios de las rutinas de la guía de pádel
- **THEN** todos tienen el bloque y un tutorial

#### Scenario: Pliometría incompleta
- **WHEN** un ejercicio de pliometría del catálogo no tiene estos datos o tiene menos de dos errores
- **THEN** la validación del catálogo falla

#### Scenario: Sin datos
- **WHEN** el usuario abre un ejercicio propio
- **THEN** no aparece "Hazlo bien"

### Requirement: Un ejercicio propio con lo mínimo
El alta de un ejercicio propio SHALL pedir el músculo principal con una sola pregunta y dejar plegada la participación del resto. Lo que ya tenga un
ejercicio con otros músculos MUST conservarse al editarlo sin desplegarlos.

#### Scenario: Solo el principal
- **WHEN** escribe el nombre, elige «Pectoral mayor» como músculo principal y guarda
- **THEN** el ejercicio queda en el pectoral, sin tocar ningún otro músculo

#### Scenario: Cambiar el principal
- **WHEN** edita un ejercicio con pectoral principal y tríceps secundario y elige otro principal
- **THEN** el nuevo sustituye al pectoral y el tríceps sigue como secundario

#### Scenario: Dos principales
- **WHEN** edita un ejercicio con cuádriceps y glúteo como principales
- **THEN** ve que el glúteo también lo es, y elegirlo no quita el cuádriceps

### Requirement: Cuarenta ejercicios más
El catálogo SHALL tener al menos 277 ejercicios y conservar todos los ids publicados. Los añadidos en esta ampliación SHALL
encontrarse al buscar y poder elegirse, y MUST NOT entrar por sí solos en planes ni propuestas.

#### Scenario: Buscar uno nuevo
- **WHEN** el usuario busca "patada de tríceps"
- **THEN** ve su ficha con ilustración, técnica y tutorial

#### Scenario: Plan ya creado
- **WHEN** el usuario actualiza la app con un plan en marcha
- **THEN** el plan tiene los mismos ejercicios

### Requirement: Ejercicios marcados para ganar flexibilidad
El catálogo SHALL marcar los ejercicios que sirven para ganar flexibilidad en isquios, caderas, espalda baja o rotación de
tronco, cada uno con su tipo (fuerza, estiramiento o movilidad) y una indicación propia de cómo hacerlo. La galería SHALL
poder filtrarse por flexibilidad y por zona.

#### Scenario: Filtrar isquios
- **WHEN** el usuario filtra por flexibilidad de isquios
- **THEN** ve ejercicios de fuerza, como el peso muerto rumano, y estiramientos, como la pinza sentado

#### Scenario: Marca inválida
- **WHEN** una marca tiene una zona desconocida, una zona repetida o una indicación vacía
- **THEN** la validación del catálogo falla

### Requirement: Cómo hacerlo para ganar flexibilidad
La ficha de un ejercicio marcado SHALL mostrar sin desplegar un bloque «Para ganar flexibilidad» con la zona, la indicación y
la dosis para ese fin, con su base. MUST NOT prometer que la ganancia es permanente ni que previene lesiones. Un ejercicio sin
marca MUST NOT mostrar el bloque.

#### Scenario: Peso muerto rumano
- **WHEN** el usuario abre la ficha del peso muerto rumano con mancuernas
- **THEN** ve «Para ganar flexibilidad · Isquios», la bajada de 3 segundos y la dosis

#### Scenario: Sin marca
- **WHEN** abre el press de banca
- **THEN** no aparece el bloque

### Requirement: Ejercicios de flexibilidad añadidos
El catálogo SHALL añadir ocho ejercicios de flexibilidad con ilustración, técnica y tutorial, sin que entren por sí solos en
planes ni propuestas. El Jefferson curl MUST avisar de empezar con 5 kg o menos y de consultar antes con dolor de espalda,
hernia, ciática u osteoporosis.

#### Scenario: Jefferson curl
- **WHEN** el usuario abre su ficha
- **THEN** ve el aviso sin desplegar nada

### Requirement: Variantes con banda, multipower, landmine, polea y mancuerna
El catálogo SHALL tener al menos 339 ejercicios y conservar todos los ids publicados. Los añadidos en esta ampliación SHALL
encontrarse al buscar, tener ilustración, técnica y tutorial, y MUST NOT entrar por sí solos en planes ni propuestas.

#### Scenario: Buscar uno nuevo
- **WHEN** el usuario busca "Zercher"
- **THEN** ve su ficha con ilustración, técnica y tutorial

#### Scenario: Plan en marcha
- **WHEN** el usuario actualiza la app con un plan en marcha
- **THEN** el plan tiene los mismos ejercicios
