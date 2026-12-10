# Proposal

## Why

El usuario ya elige ejercicios por músculo, pero la app no los convierte en entrenamiento.
Falta el paso que genera un programa semanal mínimo (dos sesiones de fuerza de cuerpo
completo), lo deja personalizar, lo coloca en un calendario junto a pádel y otras
actividades, y muestra el volumen semanal real por músculo sin imponer cifras.

## What Changes

- **Generador de rutinas**: crea Workout A y Workout B de cuerpo completo a partir de la
  selección actual de ejercicios, por huecos de patrón (empuje horizontal, tracción vertical,
  dominante de rodilla, flexión de rodilla, pantorrilla, extensión de cadera, tracción
  horizontal, extensión de rodilla, hombros o brazos, core). Ejercicios principales primero.
  Si falta selección para un hueco, propone alternativas compatibles con el equipamiento y
  el nivel, marcadas como propuestas.
- **Prescripción por objetivo** (fuerza, hipertrofia, potencia, salud) basada en ACSM 2026,
  con cada valor marcado como verificado o heurística. Sin exigir fallo ni un número fijo de
  series por músculo.
- **Personalización**: cambiar, añadir, quitar y reordenar ejercicios; series, repeticiones o
  tiempo, RIR, descanso y duración objetivo; variantes de A o B y rutinas adicionales.
  Cada edición guardada crea una versión nueva; las versiones anteriores se conservan.
- **Volumen semanal planificado** por músculo y grupo: series directas e indirectas por
  separado y una estimación ponderada con factor configurable (0,5 por defecto, convención
  del producto). Músculos incluidos, solo indirectos y no incluidos.
- **Calendario**: vista semanal y mensual, próxima sesión, completadas (marcado manual),
  pendientes, días libres, pádel y otros deportes, cardio opcional, movilidad y tests
  programados. Patrón semanal que rellena las próximas semanas. Arrastrar y soltar,
  cambiar de día y reprogramar, con alternativa por teclado. Contador visible de sesiones de
  fuerza (mínimo 2) y aviso si una semana baja de 2.
- **Recuperación**: registro de intensidad de actividades (CR-10), fatiga, dolor o molestias
  (con zona opcional), sueño opcional y disponibilidad. Recomendaciones explicables tras
  actividad intensa o fatiga alta; nunca reducen ni cancelan nada automáticamente.
- **Progresión configurable**: doble progresión, cambios de RIR por semana del bloque,
  incrementos mínimos por equipamiento, descargas voluntarias y bloques con objetivo.
  Motor en Rust con tests; se aplicará con datos reales cuando exista el registro de series.
- Migración `0003_training_plan.sql` (aditiva) y comandos IPC nuevos.

**Afecta a**: esquema SQLite (migración nueva, aditiva), comandos expuestos y capability
`main-window` (permisos nuevos), **datos de salud** (fatiga, dolor, sueño: solo en local).
No toca CSP, red ni el catálogo de ejercicios.

## Capabilities

### New Capabilities
- `training-plan`: generación de rutinas A/B desde la selección, prescripción por objetivo,
  edición, variantes, rutinas adicionales e historial de versiones.
- `training-volume`: volumen semanal planificado por músculo y grupo (directo, indirecto,
  ponderado configurable) y cobertura del programa.
- `training-calendar`: calendario semanal y mensual, sesiones de fuerza y otras actividades,
  patrón semanal, reprogramación y mínimo de dos sesiones de fuerza.
- `recovery-check-in`: registro de recuperación y recomendaciones no automáticas.
- `progression-rules`: reglas de progresión configurables, incrementos, descargas voluntarias
  y bloques.

### Modified Capabilities
- Ninguna. La selección de ejercicios (`exercise-selection`) se lee, no cambia.

## Fuera de alcance

- Interfaz de registro en vivo de series (siguiente fase). "Completada" es un marcado manual
  de la sesión, sin series; por eso el volumen es **planificado**, no realizado.
- Aplicar la progresión con datos reales (no hay registros todavía): solo configuración,
  motor testeado y vista previa explicada.
- Protocolos de tests (cribado, 1RM, etc.): el calendario solo reserva el hueco "test".
- Sincronizar con calendarios externos, notificaciones y recordatorios.
- Planes de cardio o movilidad detallados: entradas de calendario con título, duración y nota.
- Más de 2 sesiones generadas automáticamente: las rutinas extra se crean a mano.

## Suposiciones (sin preguntar)

- "Dos sesiones full body" es la elección de producto de Tito. ACSM 2026 recomienda
  ≥2 sesiones/semana trabajando todos los grupos principales, pero **no exige** que sean de
  cuerpo completo; los textos de la app lo dirán así.
- Los huecos se resuelven por patrón y músculo principal: flexión de rodilla = aislamiento de
  pierna con isquiotibiales principal; extensión de rodilla = con cuádriceps principal;
  pantorrilla = gastrocnemio o sóleo principal; dominante de rodilla = sentadilla o zancada;
  extensión de cadera = bisagra; core = antiextensión, antirrotación, antiflexión lateral,
  flexión de tronco o transporte.
- Orden de elección por hueco: referencia seleccionada > secundario > alternativa; empate por
  nivel y equipamiento del perfil. Las propuestas no se añaden a la selección del mapa.
- RIR por defecto 1–3 y descansos de 2–3 min (principales) y 1–2 min (accesorios) son
  heurísticas editables; ACSM 2026 no prescribe descansos y dice que el fallo no es necesario.
- Las fechas del calendario son **fechas civiles locales** (`YYYY-MM-DD`), no instantes; los
  instantes (creado, completado) siguen en UTC. Se registra como excepción explícita a la
  regla de fechas de CLAUDE.md.
- El patrón semanal rellena 12 semanas por delante; las sesiones movidas a mano no se pisan
  al cambiar el patrón.
- El aviso de "menos de 2 sesiones" no bloquea: borrar o mover una sesión que deja la semana
  en 1 pide confirmación.
- Escalas: intensidad de actividad CR-10 (0–10); fatiga 1–5; dolor 0–10; sueño 1–5.
  Umbrales de recomendación (p. ej. intensidad ≥7 en las 24 h previas) son heurísticas.
- Incrementos mínimos por defecto (heurísticos, editables): barra 2,5 kg, mancuernas 2 kg,
  máquina o polea 5 kg, kettlebell 4 kg; peso corporal y bandas progresan por repeticiones.
- Sin dependencias nuevas: aritmética de fechas civiles propia en el dominio.

## Impact

- Código nuevo en `crates/domain` (módulos `plan`, `volume`, `calendar`, `recovery`,
  `progression`, `civil_date`), `crates/storage` (repositorios y migración 0003),
  `src-tauri` (comandos), `src/features/plan`, `src/features/calendar`,
  `src/features/recovery` y navegación de `src/app`.
- Skills: `training-programming` (huecos A/B, valores ACSM 2026 verificados, heurísticas),
  `fitness-science/references.md` (nota sobre lo que ACSM 2026 dice y no dice).
