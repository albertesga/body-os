# Proposal

## Why

Prompt 7 de Tito: un sistema de objetivos y habilidades físicas a largo plazo que no sea una
lista de tareas, sino que enseñe las progresiones para adquirir capacidades nuevas (L-sit,
handstand, splits, rueda…) y el camino hacia objetivos de rendimiento, con registro de
intentos, duración, notas, foto o vídeo e histórico completo. Sin rankings, puntos ni
competición.

Hoy existen objetivos numéricos por métrica (`performance-targets`, tabla `metric_target`
del dashboard) pero no habilidades, etapas, hitos, intentos ni medios.

## What Changes

- **Catálogo versionado de habilidades** `data/goals/skills.json`: 26 habilidades en tres
  categorías (calistenia 12, movilidad 7, movimiento 7), cada una con etapas ordenadas y
  criterio opcional (segundos, repeticiones o "logrado"). Cada progresión indica su fuente o
  `source: null` con el rótulo "Progresión orientativa, sin fuente verificada".
- **Plantillas de objetivos de rendimiento** (7): press banca, dominadas, dead hang, 10 m,
  salto vertical, VO2max y prensión, enlazadas a métricas de evaluación ya existentes.
- **Objetivos** de tres tipos: *habilidad* (etapas), *rendimiento* (métrica de evaluación o
  e1RM de un ejercicio) y *libre* (unidad y valores propios). Cada objetivo tiene título,
  categoría, valor inicial, actual, target, unidad, fecha opcional, prioridad, hitos,
  historial y estado (activo, en pausa, completado, abandonado).
- **Progresiones personalizadas**: al crear un objetivo de habilidad se copian las etapas del
  catálogo y se pueden renombrar, añadir, quitar (si no están logradas) y reordenar; también
  se puede crear una habilidad propia desde cero.
- **Registro**: intentos con etapa, logrado o no, valor o duración (con cronómetro en
  pantalla), notas y hasta 5 fotos o vídeos por intento; marcar etapas e hitos como logrados
  y objetivos como completados. Nada se borra al completar: queda en el historial.
- **Visualización**: lista de objetivos (activos, en pausa, completados), vista de
  progresión en escalera de etapas, nivel actual, próximo hito, progreso hacia el objetivo
  y sección "Retos completados". Sin puntos, rachas, rankings ni comparación social.
- **Medios locales**: foto (JPEG, PNG, HEIC) o vídeo (MP4, MOV) elegidos con el diálogo
  nativo abierto desde Rust, validados por contenido y tamaño, copiados a la carpeta de
  datos de la app con nombre aleatorio y servidos a la WebView solo por id con un protocolo
  propio de solo lectura.
- Migración `0007_goals.sql` aditiva, 13 comandos IPC, plugin oficial `tauri-plugin-dialog`
  (solo desde Rust, sin permiso para la WebView) y CSP con `img-src`/`media-src` ampliados al
  protocolo propio.

**Afecta a**: esquema SQLite (migración nueva), comandos y permisos IPC, **seguridad Tauri**
(dependencia con acceso nativo, protocolo propio, CSP) y **datos de salud** (intentos, notas,
fotos y vídeos del cuerpo; solo en local).

## Capabilities

### New Capabilities
- `skill-progressions`: catálogo de habilidades y etapas, fuentes y progresiones propias.
- `goals`: modelo de objetivo, tipos, hitos, estados, progreso, lista y retos completados.
- `goal-attempts`: registro de intentos, duración, notas, progresión e historial.
- `goal-media`: fotos y vídeos locales de un intento, validación, visualización y borrado.

### Modified Capabilities
- `performance-targets`: un objetivo de rendimiento usa el objetivo por métrica existente
  como única fuente del valor target, del punto de partida y de la fecha.

## Fuera de alcance

- Puntos, insignias, rachas, rankings, compartir o cualquier comparación con otras personas.
- Recomendaciones automáticas de cuándo pasar de etapa o planes de entrenamiento de
  habilidades (pueden venir en un change de `training-programming`).
- Edición, recorte o compresión de vídeo; extracción de miniaturas.
- Exportar o hacer copia de seguridad de los medios; sincronización.
- Métricas de evaluación nuevas (p. ej. tiempo de L-sit como test): se registran como
  intentos del objetivo.

## Suposiciones (sin preguntar)

- **Integración con `metric_target`** (no se duplica): un objetivo de rendimiento apunta al
  destino (métrica y lado, o e1RM de un ejercicio) y lee el objetivo activo de esa tabla.
  Cambiar el target desde Objetivos o desde el Dashboard es la misma operación (archiva y
  crea). El "resultado actual" y el progreso salen de los resultados de evaluación (o del
  e1RM de entrenamiento), igual que en el Dashboard; para registrar un resultado que cuente
  se abre el flujo de evaluación con su comprobación previa. Los intentos del objetivo de
  rendimiento son prácticas con notas y medios y no cambian el progreso.
- "VO2max target" ofrece laboratorio o reloj (dos métricas distintas, no se mezclan);
  "Bench press target" ofrece test de evaluación o e1RM de entrenamiento; "Grip" pide lado.
- Progreso de una habilidad = etapas logradas / etapas totales; nivel actual = la etapa
  lograda más alta; próximo hito = la primera etapa no lograda. Las etapas se pueden lograr
  en cualquier orden.
- Un intento "logrado" en una etapa con criterio la marca como lograda si el valor cumple el
  criterio; sin criterio, basta con marcar "logrado". Se puede desmarcar una etapa (queda
  en el historial).
- Ningún objetivo se borra: se completa o se abandona. Los intentos sí se pueden borrar,
  con confirmación, y borran sus medios.
- Las fotos y vídeos se guardan tal cual (pueden contener metadatos como la ubicación); no
  salen del dispositivo y la app lo avisa al adjuntar. Límites de producto: foto ≤25 MB,
  vídeo ≤500 MB, 5 por intento.
- Avisos de seguridad: cada habilidad de nivel avanzado o con carga en muñecas, hombros o
  columna muestra la pauta de parada ya usada en evaluación ("sin referencia verificada").
- Solo macOS (decisión de Tito): el protocolo propio se prueba con la forma de URL de macOS.
