# Proposal

## Why

Prompt 5 de Tito: separar por completo entrenar de medir. Hoy Body OS solo tiene registro de
entrenamientos y e1RM derivado de series de trabajo. Falta un módulo independiente,
**Monthly Assessment**, con una biblioteca de pruebas con protocolo, resultados reales
guardados de forma inmutable, comparación honesta con el error de medición y pautas de
seguridad antes de pruebas máximas.

## División propuesta (dos changes)

El prompt completo es demasiado grande para un solo change (más de 25 tareas, dos
migraciones de naturaleza distinta). Se propone:

1. **Este change, `add-assessment-library-and-results` (fase 1)**: biblioteca de métricas
   (catálogo + propias), registro manual de resultados inmutables, comparación y seguridad.
   Ya es útil solo: "medir ahora" cualquier prueba y ver su evolución.
2. **`add-monthly-assessment-cycles` (fase 2)**: selección de métricas con frecuencia
   mensual o trimestral, ciclo nuevo cada día 1, reparto en los días 1–7, calendario de
   assessment separado, marcar hecha, omitir y reprogramar. Depende de la fase 1.

## What Changes

- Catálogo versionado `data/assessments/metrics.json` con 8 categorías (A–H) y unas 40
  pruebas del prompt; cada ficha con todos los campos pedidos (nombre, categoría,
  descripción, unidad, protocolo, método, material, frecuencia por defecto, calentamiento,
  intentos, descansos, puntuación, limitaciones, evidencia y fuentes).
- Clase de evidencia por métrica: **validada**, **estimación** o **personal**, visible siempre.
- Calidad de la medición por métrica: error típico, CV, ICC y MDC con valor, población,
  fuente y estado de verificación. **Vacío** cuando no hay dato verificado. Fuentes en
  `data/assessments/sources.json` con etiqueta V/C.
- Métricas propias del usuario (siempre "personal").
- Registro manual de resultados con intentos (mejor y media), lado derecho e izquierdo,
  condiciones de la prueba, origen del valor (medido o estimado: laboratorio, campo,
  wearable, fórmula) y campos específicos (carga, reps y RIR en fuerza; agarre y molestias
  en dead hang; método de cronometraje en sprints).
- Resultados **inmutables** (triggers SQLite). Una corrección crea un resultado nuevo que
  sustituye al anterior sin borrarlo.
- Comparación de cada resultado con el último, el mejor histórico y los de hace 3, 6 y 12
  meses, y entre dos meses. Aviso "dentro del error de medición" solo con dato verificado.
- Seguridad: comprobación previa a pruebas de alta intensidad (síntomas, enfermedad
  conocida, dolor, experiencia), pautas de parada y bloqueo con derivación.
- Migración aditiva (siguiente número libre) y comandos IPC nuevos.

**Afecta a**: esquema SQLite (migración nueva), comandos y permisos IPC, y **datos de
salud** (resultados, molestias, comprobación previa), solo en local. Sin cambios de CSP ni
plugins.

## Capabilities

### New Capabilities
- `assessment-metrics`: catálogo, fichas, clases de evidencia, calidad de medición, fuentes y métricas propias.
- `assessment-results`: registro manual, intentos, lados, condiciones, real frente a estimado, inmutabilidad y correcciones.
- `assessment-comparison`: comparación con referencias temporales, entre meses y frente al error de medición.
- `assessment-safety`: comprobación previa, pautas de parada y bloqueo de pruebas máximas.

### Modified Capabilities
- Ninguna. El módulo no lee ni escribe datos de entrenamiento.

## Fuera de alcance (fase 1)

- Ciclos mensuales, frecuencia, calendario de assessment, omitir y reprogramar (fase 2).
- Tablas normativas, percentiles o "nivel" frente a población.
- Importar datos de wearables o básculas (red o ficheros): solo entrada manual.
- Cronometraje con cámara o sensores, y cálculo de VO2max a partir de Cooper (fórmula sin
  verificar; ver diseño).
- Diagnóstico o consejo médico.

## Suposiciones (sin preguntar)

- "Real" = medido directamente con el protocolo de la ficha; "estimado" = derivado de un
  modelo (e1RM, wearable, bioimpedancia, fórmula). Es atributo del resultado, no solo de la métrica.
- Los entrenamientos nunca alimentan el assessment: un 4×4 o una serie de trabajo no cuentan
  como test. Se puede usar el mismo `exercise_id` solo como referencia de ejercicio.
- Fuerza: por defecto serie estandarizada a RIR objetivo 1–2 con 1–10 reps efectivas y e1RM
  Epley (como `strength-estimation`); 1RM directo solo con comprobación previa favorable y
  experiencia intermedia o avanzada.
- Frecuencia por defecto y reparto de intensidad son decisiones de producto, marcadas como
  "por defecto de la app", no como evidencia.
- Comparación "hace N meses": resultado válido más reciente con fecha entre (hoy − N meses −
  31 días) y (hoy − N meses); si no hay, "sin dato".
- La comprobación previa guarda solo el resultado (apto, precaución, no apto) y los ids de
  los ítems marcados, sin texto libre.
