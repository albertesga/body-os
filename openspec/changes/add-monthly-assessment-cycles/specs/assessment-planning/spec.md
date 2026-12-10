## ADDED Requirements

### Requirement: Plan de evaluación
El usuario SHALL poder elegir qué métricas (de catálogo o propias) forman su plan y, para
cada una, frecuencia mensual o trimestral y mes de inicio. Una métrica trimestral MUST
incluirse en los meses que distan 0, 3, 6 o 9 del mes de inicio.

#### Scenario: Métrica trimestral
- **WHEN** el usuario añade CMJ trimestral desde enero
- **THEN** CMJ entra en los ciclos de enero, abril, julio y octubre

#### Scenario: Quitar del plan
- **WHEN** el usuario quita una métrica del plan
- **THEN** no aparece en ciclos futuros y sus resultados anteriores se conservan

### Requirement: Generación del ciclo mensual
El primer día de cada mes, o la primera vez que se abra la app ese mes, la app SHALL generar
un ciclo con las métricas del plan que tocan ese mes. Un mes MUST tener como mucho un ciclo,
y generar MUST ser idempotente.

#### Scenario: Primer día del mes
- **WHEN** el usuario abre la app el 1 de enero con 6 métricas mensuales y 2 trimestrales que tocan
- **THEN** existe un ciclo de enero con 8 pruebas programadas

#### Scenario: Abrir dos veces
- **WHEN** abre la app dos veces el mismo día
- **THEN** sigue habiendo un solo ciclo de ese mes

#### Scenario: Primera apertura el día 10
- **WHEN** abre la app por primera vez en el mes el día 10
- **THEN** el ciclo se reparte del 10 al 16 y se avisa de que la ventana habitual ya pasó

### Requirement: Reparto en los primeros siete días
La app SHALL repartir las pruebas del ciclo en los días 1–7 sin poner todas las máximas el
mismo día: pruebas no fatigantes (peso, cintura, FC de reposo, movilidad) el primer día
disponible; potencia y velocidad antes que fuerza el mismo día; como mucho una prueba
máxima de cardio por día y un máximo configurable de pruebas máximas por día (3 por
defecto). Estas reglas MUST mostrarse como "heurística de la app, sin referencia verificada".

#### Scenario: Varias máximas
- **WHEN** el ciclo tiene Cooper, 6 minutos marcha, CMJ, 20 m, press banca y dominadas
- **THEN** Cooper y 6 minutos marcha caen en días distintos, ningún día tiene más de 3 máximas y el CMJ y el 20 m van antes que press banca si coinciden

#### Scenario: Demasiadas pruebas
- **WHEN** las máximas no caben en 7 días con el límite diario
- **THEN** las sobrantes se programan después del día 7 y se avisa

### Requirement: Estados de las pruebas del ciclo
Cada prueba del ciclo SHALL estar en uno de: programada, hecha, omitida. El usuario SHALL
poder marcarla hecha registrando un resultado (o enlazando uno del mismo día), omitirla con
motivo opcional, reprogramarla a otra fecha del mismo mes y añadir pruebas sueltas al ciclo.
Una prueba hecha MUST NOT poder volver a programada; su resultado sigue siendo inmutable.

#### Scenario: Marcar hecha
- **WHEN** el usuario registra un CMJ desde la prueba programada del día 3
- **THEN** la prueba pasa a "hecha" y enlaza ese resultado

#### Scenario: Omitir
- **WHEN** omite el test de Cooper con motivo "molestia en el gemelo"
- **THEN** la prueba queda "omitida" con el motivo y no se crea resultado

#### Scenario: Reprogramar fuera de mes
- **WHEN** intenta mover una prueba de enero al 2 de febrero
- **THEN** el comando devuelve un error de validación

### Requirement: Comparar ciclos
La app SHALL permitir comparar dos ciclos con la comparación de meses de
`assessment-comparison`, mostrando además las pruebas omitidas.

#### Scenario: Prueba omitida en uno
- **WHEN** CMJ se hizo en marzo y se omitió en abril
- **THEN** la fila de CMJ muestra el valor de marzo y "omitida" en abril
