## MODIFIED Requirements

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

## ADDED Requirements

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
