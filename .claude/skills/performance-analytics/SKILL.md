---
name: performance-analytics
description: Métricas, tendencias y visualización del rendimiento en Body OS - volumen (series efectivas por grupo muscular, tonelaje), e1RM y récords, carga interna por sRPE, adherencia, detección de estancamiento y comparación de periodos. Úsala al definir una métrica, escribir su cálculo o consulta, diseñar un gráfico o dashboard, o redactar un insight automático. Triggers - "estadísticas", "progreso", "gráfica", "dashboard", "tendencia", "volumen semanal", "tonelaje", "récord", "PR", "e1RM histórico", "carga de entrenamiento", "sRPE", "ACWR", "estancamiento", "adherencia", "insight".
---

# Performance analytics (Body OS)

Define qué se mide, cómo se calcula y qué se puede afirmar con esos datos. Usa fórmulas de
fitness-assessments (e1RM) y grupos musculares de exercise-library si están disponibles.

## Catálogo de métricas

| Métrica | Definición | Notas |
|---|---|---|
| Series efectivas | Series de trabajo con RIR ≤4 (o sin RIR registrado y no marcadas calentamiento) | Por grupo muscular; un ejercicio cuenta 1 serie para cada músculo **primario** y 0,5 para secundarios (convención del producto, configurable) |
| Tonelaje | Σ carga_kg × reps | Solo comparable dentro del mismo ejercicio |
| e1RM | Epley sobre la mejor serie válida del día | Ver rango de validez en fitness-assessments |
| Récord (PR) | Máximo histórico de e1RM, carga a N reps o reps a una carga | Indicar tipo de PR |
| Carga sRPE | RPE de sesión (CR-10) × minutos (Foster et al. 2001) | Carga interna en UA |
| Monotonía / strain | media semanal / desviación típica de la carga diaria; strain = carga semanal × monotonía (Foster 1998) | Solo descriptivo |
| Adherencia | sesiones hechas / programadas | Por semana y por bloque |

Todas las métricas se calculan en Rust a partir de los registros (fuente única) y se
versionan: si cambia una definición, sube `metric_version` y recalcula.

## Tendencias y cambios

- Suavizar con media móvil o regresión sobre ≥3 puntos; nunca concluir con 1–2 sesiones.
- Un cambio es "real" solo si supera el error de medida (error típico) o el cambio
  mínimo relevante (Hopkins). Si no se conoce el error, decir "cambio dentro de la
  variabilidad normal" en vez de afirmar mejora.
- Estancamiento: sin mejora de e1RM o reps a igual carga en 3 sesiones del ejercicio.
- Datos faltantes: excluir, no imputar ceros; indicar el número de sesiones usadas.

## Visualización

- Una métrica por gráfico, unidad en el eje, periodo explícito.
- Líneas para tendencias en el tiempo; barras para volumen semanal por grupo.
- Distinguir valores medidos y estimados (p. ej. línea discontinua para e1RM).
- Si hay skill `dataviz` disponible, seguirla para colores y accesibilidad.

## Reglas anti-alucinación

- **No predecir lesiones.** El ACWR y similares no tienen validez suficiente para
  predecir lesiones individuales (Impellizzeri et al. 2020). Si se muestra, solo como
  descriptivo y sin semáforos de "riesgo".
- No hacer afirmaciones causales ("subiste porque dormiste más") a partir de
  correlaciones del propio usuario.
- No comparar usuarios con normas poblacionales inventadas; usar solo tablas citadas.
- No mostrar más precisión de la real (e1RM redondeado al incremento de carga, % sin
  decimales).
- Cada insight automático debe poder explicarse con los datos concretos que lo generan.

## Ejemplos

- "Volumen de pecho esta semana" → series efectivas con pectoral primario (1) y
  secundario (0,5), comparadas con el objetivo del programa.
- "¿Estoy progresando en peso muerto?" → e1RM de las últimas 8 sesiones, pendiente de
  la tendencia y si supera la variabilidad; si hay <3 sesiones, decirlo.
- "Pon un semáforo de riesgo de lesión" → rechazar el semáforo, proponer gráfico de
  carga sRPE semanal descriptivo y explicar por qué.

Referencias completas y estado de verificación: [references.md](references.md).
