## MODIFIED Requirements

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

### Requirement: Estado vacío honesto
Sin consejos, la pantalla SHALL decir "Sin consejos con tus datos actuales" e indicar, por regla,
si no hay datos suficientes para evaluarla, desplegando "Qué comprobamos".

#### Scenario: Usuario nuevo
- **WHEN** no hay sesiones ni evaluaciones
- **THEN** la pantalla muestra el estado vacío y "faltan datos" en cada regla, sin recomendaciones inventadas
