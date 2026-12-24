## MODIFIED Requirements

### Requirement: Mapa SVG interactivo con dos vistas
El mapa ("Mi cuerpo", en Progreso) SHALL mostrar el cuerpo como SVG vectorial en el área central, con
vista anterior y posterior conmutables y transición suave. Cada región MUST ser un
elemento interactivo propio, no una imagen estática.

#### Scenario: Cambio de vista
- **WHEN** el usuario pulsa "Detrás"
- **THEN** se muestra la vista posterior con sus regiones interactivas y la selección se mantiene

#### Scenario: Región bilateral
- **WHEN** el usuario selecciona el bíceps en el brazo izquierdo
- **THEN** ambos bíceps aparecen seleccionados, porque la región es una sola

### Requirement: Capa de rendimiento
El mapa SHALL ofrecer una capa de rendimiento, activa por defecto en Progreso, con el estado de
actividad de cada región como relleno y la tendencia de fuerza como trama e icono. La leyenda
SHALL listar con texto los estados presentes en el mapa y, plegados, los siete. La capa MUST NOT
usar el número de series ni otra cantidad para tamaño, intensidad de color o grosor, y MUST decir
"Estado de tus datos, no tamaño ni activación muscular". Los estados MUST distinguirse sin
depender solo del color.

#### Scenario: Leyenda
- **WHEN** la capa de rendimiento está activa y solo hay regiones entrenadas y sin seleccionar
- **THEN** la leyenda muestra esos dos estados y el aviso sobre tamaño y activación, y al desplegar "Todos los colores" se ven sin seleccionar, seleccionado no entrenado, entrenado, evaluado, en mejora, estancado y sin datos suficientes

#### Scenario: Más series no cambian el dibujo
- **WHEN** el cuádriceps tiene 20 series en la semana y el bíceps 4, ambos "entrenado" sin tendencia
- **THEN** ambos se dibujan con el mismo estilo

#### Scenario: Refleja los datos guardados
- **WHEN** el usuario finaliza un entrenamiento con remo y vuelve a "Mi cuerpo"
- **THEN** el dorsal ancho pasa a "entrenado" sin reiniciar la app

## ADDED Requirements

### Requirement: Controles esenciales del mapa
A la vista el mapa SHALL ofrecer solo la vista de delante o detrás, la lista de músculos y "Más
opciones". Modo de selección, capas, zoom y limpiar SHALL estar dentro de "Más opciones", sin
perder ninguno. La lista de músculos SHALL empezar cerrada.

#### Scenario: Abrir el mapa
- **WHEN** el usuario abre "Mi cuerpo"
- **THEN** ve la figura, "Delante", "Detrás", "Músculos" y "Más opciones", sin la lista de músculos

#### Scenario: Zoom desde más opciones
- **WHEN** el usuario despliega "Más opciones" y pulsa "Acercar"
- **THEN** el mapa se amplía
