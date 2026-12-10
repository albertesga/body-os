## ADDED Requirements

### Requirement: Capa de rendimiento
El mapa SHALL ofrecer una capa de rendimiento, activa por defecto en el Dashboard, que
muestra el estado de actividad de cada región como relleno y la tendencia de fuerza como
trama e icono, con leyenda textual de los siete estados. La capa MUST NOT usar el número de
series ni otra cantidad para tamaño, intensidad de color o grosor, y la leyenda MUST decir
"Estado de tus datos, no tamaño ni activación muscular". Los estados MUST distinguirse sin
depender solo del color.

#### Scenario: Leyenda
- **WHEN** la capa de rendimiento está activa
- **THEN** la leyenda muestra sin seleccionar, seleccionado no entrenado, entrenado, evaluado, en mejora, estancado y sin datos suficientes, y el aviso sobre tamaño y activación

#### Scenario: Más series no cambian el dibujo
- **WHEN** el cuádriceps tiene 20 series en la semana y el bíceps 4, ambos "entrenado" sin tendencia
- **THEN** ambos se dibujan con el mismo estilo

#### Scenario: Refleja los datos guardados
- **WHEN** el usuario finaliza un entrenamiento con remo y vuelve al Dashboard
- **THEN** el dorsal ancho pasa a "entrenado" sin reiniciar la app

## MODIFIED Requirements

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
