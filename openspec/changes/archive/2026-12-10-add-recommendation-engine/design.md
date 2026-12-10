# Design

## Contexto

Ya existen, y se reutilizan sin duplicar lógica:
- Marcas por sesión (`workout::progression::mark`: e1RM > carga > repeticiones > duración),
  e1RM redondeado al incremento y progreso por ejercicio (`workout::progress`).
- Series del dashboard: una por métrica, origen, lado y método de cronometraje, sin
  resultados corregidos (`src-tauri/src/dashboard.rs`, `all_assessment_series`,
  `training_series`), regla de cambio a la precisión mostrada (`dashboard::card::change_of`,
  `better`) y veredicto de error de medición (`assessment::compare::verdict`, MDC95).
- Volumen hecho por músculo y semana (`dashboard::muscle::done_volume`) y volumen
  planificado (`volume::weekly_volume`).
- Objetivos, etapas, hitos, intentos e historial `goal_event`.

## Arquitectura

```
storage (SQLite) ──► src-tauri/recommend.rs: reúne entradas ya existentes
                        │  (series del dashboard, sesiones, volumen, objetivos)
                        ▼
              domain::recommend::evaluate(inputs, settings, today) ──► Vec<Recommendation>
                        │
                        ├─ filtra por decisiones guardadas (estado visible)
                        ▼
              get_recommendations ──► UI (solo presenta; sin reglas)
```

- Todo el cálculo es Rust puro y determinista: mismas entradas y misma fecha → mismas
  recomendaciones en el mismo orden. Sin reloj dentro del dominio (`today` y `offset_min`
  entran como parámetros).
- Se calcula **bajo demanda** al abrir la pantalla. No hay estado de "recomendaciones
  generadas" persistido salvo las decisiones.
- El motor solo **lee**. Ningún comando de este change escribe en tablas de plan,
  calendario, sesiones, objetivos ni evaluaciones (test de contrato que lo comprueba).

## Modelo

```rust
struct Recommendation {
    key: String,            // "<rule_id>:<subject>", p. ej. "exercise-stagnation:barbell-bench-press"
    rule: RuleRef,          // id, versión, nombre, parámetros usados con su valor y rótulo de origen
    subject: Subject,       // ejercicio, grupo muscular, métrica+lado, objetivo o "global"
    detected: Detection,    // código + datos para la frase "qué se ha detectado"
    evidence: Evidence,     // tablas/series concretas con fechas, valores y unidades SI
    options: Vec<ActionOption>, // qué podría hacer el usuario (códigos; texto en la UI)
    confidence: Confidence, // nivel + motivos
    evidence_key: String,   // huella determinista de los datos que la disparan
    question: Option<Question>, // solo recovery-decline: pregunta de fatiga 1–5
}
```

`ActionOption` puede llevar un **destino de navegación** (plan, biblioteca filtrada por grupo,
objetivo, evaluación de la métrica) para que el usuario actúe a mano. Nunca un cambio.

Textos: el dominio devuelve códigos y datos; la UI compone las frases en español (como en
`progression::RecommendationReason`). Así los textos se revisan en un único sitio y se testea
que no hay lenguaje diagnóstico.

## Reglas (versión 1)

Todos los umbrales viven en `RecommendationSettings` con su rango. Rótulos de origen:
`skill-heuristic` (heurística de una skill del proyecto) o `product` (criterio de producto,
sin fuente).

| Regla | Disparo | Parámetros (defecto, rango, origen) |
|---|---|---|
| `exercise-stagnation` | En las últimas `weeks` semanas hay ≥ `min_sessions` sesiones cerradas del ejercicio y ≥1 en las 2 × `weeks` semanas anteriores (criterio de producto: una marca antigua antes de un parón no cuenta); la mejor marca de la ventana no supera la mejor de ese periodo (mismo tipo de marca, a la precisión mostrada: e1RM al incremento; carga, luego repeticiones a esa carga) | `stagnation_weeks` 3, 2–12, product; `stagnation_min_sessions` 3, 2–10, skill-heuristic |
| `volume-deficit` | Para un grupo con referencia (objetivo propio o, si no hay, series directas planificadas), las series directas hechas quedan por debajo en cada una de las últimas `volume_weeks` semanas completas (lunes–domingo local) | `volume_weeks` 2, 1–8, product |
| `recovery-decline` | ≥ `recovery_min_series` series empeoran en sus últimos `recovery_declines` cambios consecutivos, con el último dato en los últimos `recovery_window_days` días | `recovery_declines` 2, 2–5; `recovery_min_series` 2, 1–5; `recovery_window_days` 28, 7–90; todos product |
| `side-difference` | Último resultado con ambos lados: \|D−I\| / max(D, I) ≥ `asymmetry_pct` y diferencia mayor que la precisión mostrada | `asymmetry_pct` 10, 5–50, product |
| `goal-stalled` | Objetivo abierto creado hace ≥ `goal_stall_weeks` sin progreso (etapa lograda, hito logrado o mejora del valor actual) en esas semanas | `goal_stall_weeks` 4, 2–26, product |
| `power-decline` | Una serie de potencia, velocidad o agilidad empeora en sus últimos `power_declines` cambios consecutivos, con el último dato en los últimos `power_window_days` días | `power_declines` 2, 2–5; `power_window_days` 60, 14–180; product |

Detalles:
- **Empeorar** = `better(prev, cur, dir)` a la precisión mostrada (regla del dashboard).
  Un cambio cuyo veredicto de error es `within` **no cuenta** como empeoramiento. Con veredicto
  `unknown` cuenta, pero baja la confianza y se rotula "sin dato de fiabilidad". Las métricas
  neutras (peso, cintura, FC en reposo) nunca cuentan como deterioro.
- **Series** de recovery: métricas de evaluación no neutras fuera de las categorías de
  potencia/velocidad, y e1RM de entrenamiento por ejercicio. Las de potencia: categorías
  `power-jumps` y `speed-agility`. Nunca se mezclan orígenes, lados ni métodos de
  cronometraje.
- **Recuperación – contexto**: sesiones de los últimos 14 días (fecha, series completadas,
  RIR medio frente al objetivo, días de descanso desde la anterior, descanso medio real entre
  series si se registró, si hubo dolor anotado). La pregunta de fatiga (1 muy baja – 5 muy
  alta) es opcional y se guarda con la decisión. Opciones: revisar sueño, estrés y carga
  reciente; valorar una semana más ligera (descarga opcional, heurística de
  training-programming); si hay dolor, mareo u otros síntomas, consultar a un profesional.
- **Volumen – alternativas**: hasta 3 ejercicios del catálogo y propios con músculo principal
  en el grupo, que no estén en el plan activo ni se hayan hecho en las semanas leídas, priorizando seleccionados del usuario y
  favoritos y filtrando por su equipamiento. Opciones: sumar 1–2 series (criterio de producto) a un ejercicio que
  ya hace, añadir un ejercicio, o mantener el volumen (ACSM 2026 no fija un volumen por grupo; mantenerlo es una opción de producto). Directas e indirectas se muestran por separado.
- **Diferencia entre lados**: muestra ambos lados y la diferencia del último resultado y la
  evolución de cada lado en los últimos ≤4 resultados con ambos lados; la tendencia de la
  diferencia ("se reduce", "se amplía", "estable") solo con ≥3 resultados. Si existe MDC95
  verificado y la diferencia no lo supera, se dice "dentro del error de medición". Unidades
  ordinales excluidas. Texto fijo: "No es un diagnóstico. Las diferencias entre lados son
  frecuentes; si hay dolor o molestias, consulta a un profesional sanitario."
- **Objetivo estancado – siguiente escalón** (criterio de producto): habilidades → la
  siguiente etapa pendiente; si tiene criterio numérico y hay mejor intento por debajo, se
  propone un escalón intermedio = mitad del camino entre el mejor intento y el criterio,
  redondeado hacia arriba a 1 s o 1 repetición, como etapa propia que el usuario puede añadir
  a mano. Libres → siguiente hito no logrado o, sin hitos, el mismo punto medio. Rendimiento
  → el punto medio sobre el valor actual de la métrica. Sin intentos en la ventana se dice
  "sin intentos registrados" en lugar de "estancado".
- **Potencia**: muestra las condiciones registradas de cada medida (hora, calentamiento,
  superficie, sueño, entrenamiento duro 24 h). Texto: "Puede deberse a fatiga o a cambios en
  las condiciones del test. No indica por sí solo falta de fuerza." Si el e1RM de
  entrenamiento del mismo periodo se mantiene o mejora, se muestra como dato.

## Confianza (criterio de producto, `confidence_version` 1)

1. Base: **alta** si los puntos usados ≥ 2 × mínimo de la regla; **moderada** si llegan al mínimo;
   **baja** por debajo. En recuperación cuentan métricas distintas (los dos lados de un test son una);
   en potencia, las medidas dentro de la ventana.
2. Baja un nivel (mínimo **baja**) por cada motivo presente:
   - algún valor estimado (e1RM sin RIR, resultado de evaluación estimado);
   - sin dato de fiabilidad verificado en algún cambio usado (veredicto `unknown`);
   - condiciones o método distintos entre medidas comparadas;
   - más de la mitad de las series de trabajo sin RIR (reglas de entrenamiento);
   - referencia de volumen tomada del plan (no un objetivo propio) — no baja, se informa.
3. La UI muestra el nivel y la lista de motivos. Nunca porcentajes de probabilidad.

## Visibilidad y decisiones

Estado por `key` a partir de la última decisión:

| Última decisión | Se muestra de nuevo cuando |
|---|---|
| ninguna | siempre que la regla dispare |
| `accepted` | cambia `evidence_key` |
| `ignored` | cambia `evidence_key` o pasan `ignore_days` (14, 1–90, product) |
| `dismissed` | el usuario la restaura (decisión `restored`) |

`evidence_key` = cadena determinista con los ids y fechas de los datos que disparan (p. ej.
ids de sesión de la ventana), sin hash criptográfico ni dependencia nueva.

`decide_recommendation` **recalcula** la recomendación en Rust y guarda esa instantánea; no
acepta instantáneas de la WebView. Si la recomendación ya no existe o su `evidence_key`
cambió, devuelve error tipado `stale` y la UI recarga.

Utilidad por regla: contadores de aceptadas, ignoradas y descartadas (con motivos), y tasa de
aceptación solo con ≥5 decisiones de la regla (si no, "pocas decisiones").

## Datos (migración `0009_recommendations.sql`, aditiva)

```sql
CREATE TABLE recommendation_settings (id INTEGER PRIMARY KEY CHECK (id = 1),
  stagnation_weeks INTEGER NOT NULL CHECK (... BETWEEN 2 AND 12), ... , ignore_days ...) STRICT;
INSERT INTO recommendation_settings VALUES (1, 3, 3, 2, 2, 2, 28, 10, 4, 2, 60, 14);

CREATE TABLE volume_target (group_id TEXT PRIMARY KEY CHECK (length(group_id) BETWEEN 1 AND 64),
  weekly_direct_sets INTEGER NOT NULL CHECK (weekly_direct_sets BETWEEN 1 AND 40),
  updated_at TEXT NOT NULL) STRICT;

CREATE TABLE recommendation_decision (id INTEGER PRIMARY KEY,
  rec_key TEXT NOT NULL CHECK (length(rec_key) BETWEEN 1 AND 160),
  rule_id TEXT NOT NULL, rule_version INTEGER NOT NULL,
  evidence_key TEXT NOT NULL CHECK (length(evidence_key) <= 2000),
  decision TEXT NOT NULL CHECK (decision IN ('accepted','ignored','dismissed','restored')),
  reason TEXT NULL CHECK (reason IN ('not-applicable','incorrect','already-known','other')),
  fatigue INTEGER NULL CHECK (fatigue BETWEEN 1 AND 5),
  confidence TEXT NOT NULL, snapshot TEXT NOT NULL CHECK (length(snapshot) <= 65536),
  decided_at TEXT NOT NULL) STRICT;
-- Solo inserción: triggers que rechazan UPDATE y DELETE.
```

Límite de producto: 20 000 decisiones; al superarlo se rechaza con error tipado (no se borra
historial en silencio).

## Comandos (capability `main`, `AppError` tipado)

| Comando | Qué hace |
|---|---|
| `get_recommendations(offset_min)` | Calcula y devuelve visibles, número de ocultas y la fecha de cálculo |
| `decide_recommendation(input)` | `key`, `evidence_key`, decisión, motivo y fatiga opcionales; recalcula y guarda |
| `get_recommendation_feedback()` | Historial de decisiones (más recientes primero, paginado) y utilidad por regla |
| `save_recommendation_settings(settings)` | Valida rangos en Rust y guarda |
| `save_volume_targets(targets)` | Lista completa `(group_id, sets \| null)`; valida grupos del vocabulario |

## Asistente de IA futuro (solo contrato)

```rust
pub trait RecommendationAssistant {
    fn explain(&self, req: &AssistantRequest) -> Result<AssistantReply, AssistantError>;
}
pub struct AssistantRequest { recommendations: Vec<Recommendation>, question: Option<String>, locale: String }
pub struct AssistantReply { text: String, cited_keys: Vec<String> }
pub struct OfflineAssistant; // devuelve AssistantError::Unavailable
```

Reglas del contrato (doc comments y spec): el asistente solo explica recomendaciones ya
calculadas; no crea, borra, reordena ni cambia recomendaciones, umbrales ni el plan; el
motor determinista sigue siendo la fuente de verdad; la petición no incluye perfil ni datos
fuera de la evidencia; una implementación remota exigirá decisión explícita y consentimiento
(CLAUDE.md). No se expone ningún comando IPC ni se añade dependencia.

## UI (`src/features/recommendations`)

- Entrada "Recomendaciones" en la navegación.
- **Activas**: tarjetas ordenadas por regla y confianza; cada una con Qué se ha detectado,
  Datos (tabla y, si hay serie, gráfico pequeño de una métrica), Regla (nombre, versión,
  umbrales con su rótulo), Qué podrías hacer (con enlaces), Confianza y motivos, y los avisos
  fijos. Botones Aceptar, Ignorar y Descartar (motivo opcional). Estado vacío honesto: "Sin
  recomendaciones con tus datos actuales" y qué datos faltan para cada regla.
- **Historial y utilidad**: decisiones con fecha local y restaurar descartadas; tabla de
  utilidad por regla.
- **Reglas**: umbrales editables con rango, valor por defecto y origen; objetivos semanales
  por grupo muscular.

## Riesgos

- Ruido si el usuario falla sesiones (muchos déficits de volumen): se agrupa uno por grupo y
  la confianza informa; se revisará con el uso (por eso se guardan decisiones).
- Umbrales sin fuente: rotulados como criterio de producto y configurables.
- Rendimiento: cálculo sobre todo el historial local; se limita a las ventanas de cada regla.
