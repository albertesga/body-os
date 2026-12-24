# Segunda iteración: pantallas secundarias simples y visuales

## Why
El camino principal (Hoy, sesión guiada, Plan, Ejercicios, Objetivos) ya es visual y directo, pero
lo que hay a un clic sigue siendo la app técnica anterior: el alta es un formulario gris sin una
sola imagen, los consejos enseñan identificadores de reglas y tablas, Evaluación lista decenas de
pruebas con etiquetas técnicas, "Mi cuerpo" abre con doce controles, el historial son filas de
texto y un informe ocupa varias pantallas seguidas.

## What Changes
- **Alta**: pantalla partida con vídeo o ilustración, una pregunta por paso, objetivos y material
  como tarjetas ilustradas, duración con botones y datos opcionales plegados.
- **Progreso**: figura del cuerpo con lo trabajado, gráfico a todo el ancho, últimos
  entrenamientos con imagen y el primer consejo en lenguaje llano.
- **Consejos** (antes Recomendaciones): ilustración, frase y qué hacer; datos, regla y confianza
  en "Por qué te lo decimos".
- **Medirte** (antes Evaluación): tus medidas con su último valor y categorías ilustradas; filtros
  y comparación, plegados.
- **Mi cuerpo**: solo delante/detrás a la vista; el resto de controles, en "Más opciones".
- **Historial**: tarjetas ilustradas y detalle legible, con las series en una línea por ejercicio.
- **Informes**: se abre el último; un vistazo primero y las quince secciones plegadas.
- **Detalle de objetivo**: camino con el color de su zona, "Entrenar esta fase" como acción
  principal y el resto en "Más opciones".
- **Ajustes** sin títulos repetidos, **Ejercicios** con "En tu plan" primero y final de sesión más
  visual, sin "0 kg" en ejercicios con el peso del cuerpo.

## Capabilities

### New Capabilities
Ninguna.

### Modified Capabilities
- `app-shell`: lo técnico queda plegado y las listas de entrenamientos llevan ilustración.
- `user-profile`: el alta es ilustrada y por preguntas.
- `performance-dashboard`: contenido del resumen de Progreso y paneles sin datos plegados.
- `body-map`: controles esenciales y leyenda con los estados presentes.
- `workout-history`: lista ilustrada, filtros plegados y detalle legible.
- `assessment-metrics`: entrada visual por medidas propias y categorías.
- `recommendation-engine`: orden y pliegue de la explicación.
- `recommendation-feedback`: nombres llanos de las decisiones.
- `progress-reports`: abre el último informe y pliega las secciones.
- `goals`: acciones del detalle.
- `guided-workout`: resumen final con imagen.
- `exercise-library`: "En tu plan" al principio de la galería.

## Impact
Frontend (`src/`) y un clip ya incluido (`conventional-deadlift`), regenerado con el color de su zona
desde la misma fuente. Sin cambios de base de datos, comandos, permisos, CSP ni dependencias. Los
datos guardados y los cálculos en Rust no cambian.

## Fuera de alcance
- Cambios en reglas, fórmulas, umbrales, textos de evidencia o catálogos.
- Ejercicios, retos o vídeos nuevos (van en otro change si hay fuentes con licencia compatible).
- El PDF y las exportaciones de informes.
- Sincronización, avisos del sistema e idiomas nuevos.
