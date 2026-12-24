## MODIFIED Requirements

### Requirement: Rendimiento dentro de Progreso
Progreso SHALL abrir con un resumen en lenguaje llano: ejercicios que suben, se mantienen o
bajan, la evolución del elegido, una figura del cuerpo con los músculos entrenados o evaluados,
los últimos entrenamientos con imagen y el primer consejo activo. El mapa con capa de rendimiento
y los cinco paneles de dimensión SHALL estar en "Mi cuerpo". Todos los datos MUST salir de los
registros guardados; sin datos, cada sección MUST decirlo o no mostrarse, sin valores de ejemplo.

#### Scenario: Primer uso sin datos
- **WHEN** el usuario no ha registrado entrenamientos ni evaluaciones
- **THEN** Progreso dice que aparecerá tras el primer entrenamiento, no dibuja ningún gráfico y "Mi cuerpo" muestra los cinco paneles con "falta por medir"

#### Scenario: Datos reales
- **WHEN** el usuario registró 74,2 kg de peso ayer
- **THEN** la tarjeta "Peso" de composición corporal en "Mi cuerpo" muestra 74,2 kg como valor actual con su fecha

#### Scenario: Figura del cuerpo
- **WHEN** el pectoral está entrenado y el cuádriceps elegido pero sin entrenar
- **THEN** la figura colorea el pectoral con su zona, deja el cuádriceps en gris y el texto nombra los elegidos sin entrenar, sin recuentos ni porcentajes

#### Scenario: Primer consejo
- **WHEN** hay consejos activos
- **THEN** Progreso muestra la frase del primero con su ilustración, sus advertencias y "No es un diagnóstico médico", y abre Consejos al pulsarlo; sin consejos, no ocupa espacio

### Requirement: Claridad con muchas métricas
Cada panel SHALL mostrar primero las métricas con datos como tarjetas compactas con mini
gráfico, agrupar las que faltan por medir en una sección plegada y expandir una sola
tarjeta a la vez con su gráfico completo. Los paneles SHALL poder plegarse y los que no tienen
ningún dato SHALL empezar plegados.

#### Scenario: Panel con muchas métricas
- **WHEN** condición muscular tiene 12 métricas con datos y 5 sin datos
- **THEN** se ven 12 tarjetas compactas, "Falta por medir (5)" plegado y ninguna tarjeta expandida hasta pulsar una

#### Scenario: Panel sin datos
- **WHEN** movilidad y equilibrio no tiene ninguna métrica con datos en el periodo
- **THEN** su panel aparece plegado, dice que no hay datos y se puede desplegar
