# Proposal

## Why

Prompt 8 de Tito: convertir los datos guardados en informes útiles, sobre todo un **informe
mensual**, y poder comparar la evolución anual. Hoy los datos viven repartidos en
historial, evaluación, dashboard y objetivos, y no hay un documento que se pueda guardar,
releer o exportar, ni una comparación honesta mes a mes.

## What Changes

- **Informe mensual** de un mes natural (`AAAA-MM`, fechas locales) con las 15 secciones del
  prompt: resumen, entrenamientos, adherencia semanal, fuerza, evolución muscular, potencia,
  velocidad, cardio y VO2max, movilidad, equilibrio, composición corporal, objetivos y
  retos, marcas personales, métricas que faltan y próximas prioridades.
- **Comparaciones** de cada serie (misma métrica, origen, lado y método de cronometraje)
  contra el mes anterior, hace 3 meses y hace 12 meses: valor absoluto, cambio absoluto en
  su unidad y cambio relativo (%) cuando tiene sentido.
- **Cinco estados honestos** por comparación: mejora observada, cambio posiblemente no
  significativo, sin variación, deterioro observado y sin datos suficientes. Reutilizan la
  regla de cambio del dashboard (`dashboard::card`, decidida por Tito) y el veredicto de
  error de medición de `assessment::compare`; no se duplica lógica.
- **Informe anual** de un año natural: evolución por mes, mejores resultados, objetivos
  completados y pendientes, progresión física por dimensión, entrenamiento acumulado y
  tendencia de cada métrica (con mínimo de medidas).
- **Visualizaciones**: gráficos temporales (uno por métrica), tablas, mapa anatómico del
  mes o del año, progreso de objetivos y tablas de comparación, en la pantalla y en el PDF.
- **Instantánea inmutable**: cada informe se guarda con su fecha de generación (UTC), zona
  horaria, versión de métricas y los datos de origen usados (ids y valores). Volver a
  generar crea otro informe; nunca se reescribe uno existente.
- **Exportación** a PDF (diseño profesional, generado en Rust), CSV (con protección contra
  inyección de fórmulas) y JSON (la instantánea tal cual). El diálogo de guardar se abre
  desde Rust; la WebView nunca ve ni elige rutas.
- Pantalla **Informes**: generar, listar, abrir, exportar y borrar informes.
- Migración `0008_reports.sql` aditiva y seis comandos IPC nuevos.

**Afecta a**: esquema SQLite (migración nueva), comandos y permisos IPC, escritura de un
archivo elegido por el usuario en el diálogo nativo, dependencia nueva para PDF (`typst`
0.15.1 + `typst-pdf`, sin acceso nativo ni red). Lee datos de salud ya guardados, solo en
local. Sin cambios de CSP ni de capabilities de plugins para la WebView.

## Capabilities

### New Capabilities
- `progress-reports`: generación de informes mensuales y anuales, sus secciones, la
  instantánea inmutable y la pantalla de informes.
- `report-comparisons`: comparaciones mes a mes y año a año, cambio absoluto y relativo,
  y los cinco estados honestos.
- `report-export`: exportación a PDF, CSV y JSON con diálogo nativo desde Rust.

### Modified Capabilities
- Ninguna. El dashboard, la evaluación y los objetivos no cambian de comportamiento; el
  informe solo lee sus datos y reutiliza sus reglas de dominio.

## Fuera de alcance

- Puntuación global o por dimensión, medias entre métricas distintas, rankings, semáforos.
- Recomendaciones de entrenamiento generadas (las "próximas prioridades" son solo hechos
  con su regla explicada, ver Suposiciones).
- Informes semanales o de periodos libres, envío por correo, impresión directa, sync.
- Idioma inglés del PDF (la UI aún no tiene idiomas; pendiente en CLAUDE.md).
- Imágenes o vídeos de objetivos dentro del PDF.

## Suposiciones (sin preguntar)

- **Mapa de estados** (sobre la regla del dashboard): cambio a la precisión mostrada = 0 →
  *sin variación*; |cambio| ≤ MDC95 verificado → *cambio posiblemente no significativo*;
  cambio en el sentido de mejora que supera el error verificado → *mejora observada*; sin
  dato de fiabilidad → *mejora/deterioro observado* con la etiqueta "sin dato de
  fiabilidad" (regla "por dirección con aviso" que Tito eligió para el dashboard); sin valor
  en uno de los dos meses → *sin datos suficientes*. Métricas neutras sin objetivo (peso,
  cintura…) → "cambio observado, sin valoración", nunca mejora ni deterioro.
- **Valor del mes**: evaluación = último resultado válido del mes (como
  `compare_assessment_months`); e1RM de entrenamiento = mejor e1RM de sesión del mes
  (estimado, redondeado al incremento de carga).
- **Tendencia anual**: estado del primer al último valor del año; con menos de 3 medidas
  en el año, "sin datos suficientes" (performance-analytics: no concluir con 1–2 puntos),
  aunque se muestren los valores.
- **Adherencia semanal**: semanas lunes–domingo que tocan el mes, solo días del mes;
  sesiones planificadas del calendario (no descanso) completadas / planificadas. Sin plan:
  "sin plan esa semana", nunca 0 %.
- **Marcas personales**: mejor valor histórico de una serie alcanzado en el periodo, con el
  estado frente a la marca anterior (una marca dentro del error se marca como posiblemente
  no significativa).
- **Métricas que faltan**: métricas del catálogo vigentes y propias activas sin resultado
  en el mes, agrupadas por dimensión, y subdimensiones sin métrica en el catálogo.
- **Próximas prioridades**: lista de hechos con su regla visible, sin consejos: objetivos
  abiertos con fecha en los próximos 60 días, objetivos por métrica con fecha cercana,
  deterioros observados del mes, dimensiones sin ninguna medida en 3 meses y semanas con
  sesiones planificadas sin completar. 60 días y 3 meses son umbrales de producto, sin
  referencia, etiquetados así.
- Mes en curso: se permite generar; el informe dice "datos hasta el AAAA-MM-DD".
- Unidades: SI en la instantánea; PDF y CSV muestran la unidad de peso elegida en ajustes de
  entrenamiento (kg o lb) con la columna de unidad explícita.
- PDF solo en español, con una fuente sans OFL embebida (sin fuentes del sistema).
- Borrar un informe es posible (control de los propios datos) y pide confirmación.
- Mapa anatómico del PDF: la geometría del mapa pasa a un JSON compartido en
  `data/anatomy/` que leen la UI y Rust (mismo dibujo, sin duplicar).
