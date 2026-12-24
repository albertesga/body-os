## MODIFIED Requirements

### Requirement: Rendimiento dentro de Progreso
Progreso SHALL abrir con "Mis marcas" en lenguaje llano: qué ejercicios suben, se mantienen o bajan,
la mejor marca de cada uno, el botón para apuntar otra y la evolución del elegido. Después SHALL
mostrar una figura del cuerpo con los músculos entrenados o evaluados, los últimos entrenamientos con
imagen y el primer consejo activo. El mapa con capa de rendimiento y los cinco paneles de dimensión
SHALL estar en "Mi cuerpo". Todos los datos MUST salir de lo guardado, sin valores de ejemplo.

#### Scenario: Primer uso sin datos
- **WHEN** el usuario no ha registrado entrenamientos, marcas ni evaluaciones
- **THEN** Progreso dice que aparecerá tras el primer entrenamiento o al apuntar una marca, ofrece las dos cosas, no dibuja ningún gráfico y "Mi cuerpo" muestra los cinco paneles con "falta por medir"

#### Scenario: Datos reales
- **WHEN** el usuario registró 74,2 kg de peso ayer
- **THEN** la tarjeta "Peso" de composición corporal en "Mi cuerpo" muestra 74,2 kg como valor actual con su fecha

#### Scenario: Figura del cuerpo
- **WHEN** el pectoral está entrenado y el cuádriceps elegido pero sin entrenar
- **THEN** la figura colorea el pectoral con su zona, deja el cuádriceps en gris y el texto nombra los elegidos sin entrenar, sin recuentos ni porcentajes

#### Scenario: Primer consejo
- **WHEN** hay consejos activos
- **THEN** Progreso muestra la frase del primero con su ilustración, sus advertencias y "No es un diagnóstico médico", y abre Consejos al pulsarlo; sin consejos, no ocupa espacio

### Requirement: Fuerza de entrenamiento separada de los tests
En fuerza, la app SHALL mostrar además una tarjeta por ejercicio con el e1RM de entrenamientos y
marcas apuntadas, etiquetada "entrenamiento · estimación", y MUST NOT mezclarla con el e1RM del test
del mismo ejercicio ni con otros ejercicios.

#### Scenario: Press banca en test y entrenamiento
- **WHEN** hay e1RM de test de press banca y e1RM de sesiones de press banca
- **THEN** aparecen dos tarjetas distintas, cada una con su serie

### Requirement: Casos especiales de la clasificación
Métricas de sentido neutro sin objetivo MUST clasificarse como "cambio sin sentido de
mejora" (sube o baja); con objetivo, el sentido lo marca el objetivo y la UI MUST decir
"Hacia tu objetivo" o "Lejos de tu objetivo", nunca que la persona ha mejorado. El e1RM de
entrenamiento MUST requerir 4 o más sesiones o marcas en el periodo; con menos, "sin datos
suficientes".

#### Scenario: Entrenamiento con pocas sesiones
- **WHEN** el press de banca tiene 3 sesiones con e1RM en el periodo
- **THEN** su tarjeta de entrenamiento aparece como "sin datos suficientes" y no en mejorado ni empeorado

#### Scenario: Peso con objetivo
- **WHEN** el objetivo de peso es 73 kg y el peso baja de 78 a 74 kg
- **THEN** la tarjeta dice "Hacia tu objetivo" y no "Ha mejorado"

#### Scenario: Peso sin objetivo
- **WHEN** el peso baja de 75 kg a 74,2 kg sin objetivo
- **THEN** aparece como "Cambio sin sentido de mejora" con "−0,8 kg", sin decir mejorado ni empeorado
