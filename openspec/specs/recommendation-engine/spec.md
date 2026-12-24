# recommendation-engine Specification

## Purpose

Calcular en local, con reglas deterministas y explicables, recomendaciones a partir de los datos reales del usuario, con confianza honesta, sin diagnósticos y sin modificar nunca el programa.

## Requirements

### Requirement: Cálculo determinista y local
La app SHALL calcular las recomendaciones en Rust, bajo demanda y a partir solo de los datos
guardados en local (sesiones, series, cargas, repeticiones, RIR, descansos, volumen,
evaluaciones, historial de métricas y objetivos). El cálculo MUST ser determinista: con los
mismos datos y la misma fecha local devuelve las mismas recomendaciones en el mismo orden.
MUST NOT usar red, modelos de IA ni procesos en segundo plano.

#### Scenario: Mismo resultado
- **WHEN** se piden las recomendaciones dos veces sin cambiar datos ni fecha
- **THEN** ambas respuestas son idénticas

#### Scenario: Sin conexión
- **WHEN** el equipo no tiene red
- **THEN** las recomendaciones se calculan igual y no se intenta ninguna conexión

### Requirement: Nunca modificar el programa
Generar, aceptar, ignorar, descartar o restaurar una recomendación MUST NOT crear, cambiar ni
borrar rutinas, plan, calendario, sesiones, objetivos, evaluaciones ni objetivos de métricas.
Aceptar SHALL solo registrar la decisión y ofrecer un enlace a la pantalla donde el usuario
puede actuar a mano.

#### Scenario: Aceptar un déficit de volumen
- **WHEN** el usuario acepta "volumen de espalda por debajo de tu objetivo"
- **THEN** el plan y el calendario no cambian y la app ofrece "Abrir plan"

### Requirement: Transparencia de cada recomendación
Cada consejo SHALL mostrar a la vista qué se ha detectado, qué podría hacer el usuario y que no es
un diagnóstico ni cambia el plan. Desplegando "Por qué te lo decimos" SHALL incluir los datos que
lo justifican (fechas locales, valores con unidad y número de datos); la regla con su id, versión
y umbrales con su rótulo de origen ("heurística de práctica habitual, sin estudio que fije el
número", "criterio de producto, sin fuente" o "valor que has elegido"); y la confianza con sus
motivos.

#### Scenario: Estancamiento explicado
- **WHEN** se muestra un consejo de estancamiento del press de banca y el usuario despliega la explicación
- **THEN** la tarjeta lista las sesiones con su marca, nombra la regla `exercise-stagnation` v1 con "3 semanas" y "3 sesiones" y sus rótulos, y muestra la confianza con motivos

#### Scenario: A primera vista
- **WHEN** se muestra ese consejo sin desplegar nada
- **THEN** se ven la ilustración del press de banca, qué se ha detectado, las opciones y las advertencias

### Requirement: Nivel de confianza basado en los datos
La confianza SHALL ser baja, moderada o alta, calculada en Rust: alta con al menos el doble
del mínimo de datos de la regla, moderada desde el mínimo y baja por debajo; cada motivo de
calidad baja un nivel (mínimo baja): valores estimados, sin fiabilidad verificada,
condiciones distintas, mayoría de series sin RIR o diferencia dentro del error. La UI MUST
mostrar los motivos y el rótulo "criterio de producto", nunca como porcentaje.

#### Scenario: Pocos datos y estimados
- **WHEN** una regla de mínimo 3 usa 4 sesiones y una tiene e1RM sin RIR
- **THEN** la confianza es baja con los motivos "datos justos para la regla" y "valores estimados"

#### Scenario: Datos abundantes y medidos
- **WHEN** una regla de mínimo 3 usa 6 sesiones medidas con RIR en todas las series
- **THEN** la confianza es alta sin motivos de rebaja

### Requirement: No es un diagnóstico
Toda recomendación SHALL mostrar "No es un diagnóstico médico" y "No se ha cambiado nada de
tu plan". Los textos MUST NOT nombrar lesiones, patologías ni causas médicas, MUST NOT
afirmar causas a partir de correlaciones y SHALL derivar a un profesional sanitario cuando
mencionen dolor u otros síntomas.

#### Scenario: Textos revisados
- **WHEN** el test recorre todos los textos de recomendaciones de la UI
- **THEN** ninguno contiene términos diagnósticos de la lista prohibida y los que mencionan dolor incluyen la derivación

### Requirement: Umbrales configurables
Los umbrales de cada regla SHALL poder editarse con su valor por defecto y su rango visibles;
Rust MUST validar los rangos y rechazar valores fuera de ellos con un error tipado. Los
cambios aplican al siguiente cálculo y no alteran decisiones guardadas.

#### Scenario: Valor fuera de rango
- **WHEN** el usuario guarda 1 semana como umbral de estancamiento (rango 2–12)
- **THEN** el comando devuelve un error de validación y el valor anterior se conserva

### Requirement: Estado vacío honesto
Sin consejos, la pantalla SHALL decir "Sin consejos con tus datos actuales" e indicar, por regla,
si no hay datos suficientes para evaluarla, desplegando "Qué comprobamos".

#### Scenario: Usuario nuevo
- **WHEN** no hay sesiones ni evaluaciones
- **THEN** la pantalla muestra el estado vacío y "faltan datos" en cada regla, sin recomendaciones inventadas
