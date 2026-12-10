# Proposal

## Why

Prompt 6 de Tito: un dashboard principal que muestre cómo evoluciona su cuerpo, con el mapa
anatómico como protagonista, cinco dimensiones con evolución propia y **sin nota global**.
Ya existen los datos (selección muscular, plan y volumen, registro de entrenamientos con
e1RM, resultados de evaluación con comparación), pero cada uno vive en su pantalla y no hay
objetivos numéricos por métrica.

## What Changes

- **Pantalla Dashboard** como pantalla de inicio: mapa corporal al centro con una capa de
  rendimiento, resumen descriptivo y cinco paneles de dimensión.
- **Capa de rendimiento del mapa** con dos canales independientes: *actividad* (sin
  seleccionar, seleccionado sin entrenar, entrenado, evaluado) como relleno y *tendencia de
  fuerza* (en mejora, estancado, sin datos suficientes) como trama e icono. Nunca se colorea
  por número de series ni se insinúa tamaño o activación.
- **Cinco dimensiones**: condición muscular, cardiorrespiratoria, velocidad y agilidad,
  movilidad y equilibrio, y composición corporal, con sus subdimensiones. Mapa versionado
  `data/dashboard/dimensions.json` de métrica → dimensión/subdimensión. Las subdimensiones
  sin métrica en el catálogo (medidas de hipertrofia, reactividad, equilibrio) se muestran
  como "sin métrica en el catálogo" con acceso a crear una métrica propia.
- **Tarjeta por métrica**: actual, anterior, cambio absoluto, cambio % cuando tiene sentido,
  mejor marca, objetivo y gráfico propio. Fuerza incluye además el e1RM de entrenamiento por
  ejercicio, en series separadas de los tests.
- **Filtros de periodo** 1 m, 3 m, 6 m, 1 año y todo, y **comparar con el periodo anterior**
  de la misma duración.
- **Resumen**: mejorado, mantenido, empeorado, falta por medir y objetivos cerca, según la
  regla de cambio elegida por Tito (ver Suposiciones), sin ninguna puntuación.
- **Objetivos por métrica** (nuevo): valor objetivo y fecha opcional para una métrica de
  evaluación o el e1RM de un ejercicio; editar archiva el anterior y crea uno nuevo.
- **Panel de músculo**: ejercicios, volumen semanal realizado (directo e indirecto) y
  planificado, histórico del ejercicio de referencia, última evaluación vinculada y objetivos.
- Migración `0006_metric_targets.sql` aditiva y cuatro comandos IPC nuevos.

**Afecta a**: esquema SQLite (migración nueva), comandos y permisos IPC. Lee datos de salud
ya guardados, solo en local. Sin cambios de CSP, plugins ni red.

## Capabilities

### New Capabilities
- `performance-dashboard`: pantalla, dimensiones, tarjetas, gráficos, periodos, resumen y
  ausencia de score global.
- `performance-targets`: objetivos por métrica, progreso y "cerca del objetivo".
- `muscle-performance`: estado de actividad y tendencia por músculo, volumen realizado y
  detalle al pulsar un músculo.

### Modified Capabilities
- `body-map`: capa de rendimiento y panel lateral con métricas reales (antes, hueco vacío).

## Fuera de alcance

- Cualquier puntuación global o por dimensión, semáforos de riesgo o predicción de lesión.
- Normas poblacionales o percentiles.
- Métricas nuevas en el catálogo de evaluación (perímetros, reactividad, equilibrio): se
  cubren con métricas propias hasta un change con fuentes verificadas.
- Exportar el dashboard, sincronización, notificaciones.
- Fase 2 de evaluación (ciclos mensuales) y de planificación (recuperación).

## Suposiciones (sin preguntar)

- El dashboard sustituye al mapa como pantalla de inicio; el mapa conserva selección,
  cobertura y resaltado como modos.
- Músculo "evaluado": tiene un resultado válido en el periodo de una métrica ligada a un
  ejercicio cuyo músculo principal es ese (hoy: e1RM de press banca, prensa y hip thrust;
  repeticiones de dominadas y fondos; tiempo de dead hang y planchas). El resto de métricas no se asignan a músculos.
- Tendencia de un músculo = la del e1RM de entrenamiento de su **ejercicio de referencia**
  (no se mezclan ejercicios, `strength-estimation`). "Estancado" = sin mejora del e1RM en
  las 3 últimas sesiones frente a la mejor anterior (performance-analytics); hace falta ≥4
  sesiones con e1RM en el periodo, si no "sin datos suficientes". El mínimo de 4 y la
  comparación con la mejor anterior son convención de producto, no un umbral de la evidencia.
- "Cerca del objetivo": se ha recorrido ≥80 % del camino desde el valor al fijarlo hasta el
  objetivo. Umbral de producto, sin referencia, etiquetado así y configurable más adelante.
- Cambio % no se muestra para unidades ordinales (nivel de progresión) ni si el valor
  anterior es 0.
- Volumen realizado: series completadas no de calentamiento de entrenamientos finalizados o cancelados,
  con la misma regla directo/indirecto que `training-volume`.
- **Regla de mejorado/empeorado** (decidida por Tito, 2026-12-10): por dirección del último
  cambio en el sentido de mejora, con aviso de fiabilidad en cada elemento.
