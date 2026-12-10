---
name: fitness-assessments
description: Evaluaciones de condición física en Body OS - cribado previo a la actividad (PAR-Q+, algoritmo ACSM), estimación de 1RM, tests de fuerza y resistencia (sentadilla en silla 30 s, flexiones, prensión manual), frecuencia cardiaca máxima y zonas, y composición corporal (cintura/altura, IMC con limitaciones). Úsala al diseñar un test, su protocolo, fórmula, interpretación o la pantalla que lo presenta. Triggers - "test", "evaluación", "valoración inicial", "1RM", "RM estimado", "fórmula de Epley", "Brzycki", "frecuencia cardiaca máxima", "zonas de pulso", "Karvonen", "PAR-Q", "cribado", "composición corporal", "IMC", "cintura", "dinamometría".
---

# Fitness assessments (Body OS)

Protocolos y fórmulas de valoración, con su error y sus límites. Los resultados se guardan
como mediciones; las tendencias las analiza performance-analytics.

## 1. Cribado previo (siempre primero)

- Usar el **PAR-Q+** o el algoritmo de cribado de ACSM (Riebe et al. 2015, recogido en
  GETP 12.ª ed.): se basa en actividad actual, enfermedad cardiovascular, metabólica o
  renal conocida, y signos o síntomas.
- Cualquier "sí" en síntomas o enfermedad conocida → la app **no** propone tests máximos
  ni planes intensos y muestra derivación a profesional sanitario.
- La app no diagnostica. Textos tipo: "Te recomendamos consultar con un profesional
  sanitario antes de...".

## 2. Fuerza máxima estimada (e1RM)

| Fórmula | Expresión | Uso |
|---|---|---|
| Epley | `1RM = w × (1 + reps/30)` | reps ≤10 |
| Brzycki | `1RM = w × 36 / (37 − reps)` | reps ≤10 |

- Calcular solo con series de 1–10 reps llevadas cerca del fallo (RIR ≤2). Con más reps
  el error crece; mostrar "estimación poco fiable".
- Si hay RIR, usar `reps_efectivas = reps + RIR`.
- Mostrar como estimación redondeada al incremento de carga, nunca con decimales falsos.
- Elegir **una** fórmula por defecto (Epley) y mantenerla para que las tendencias sean
  comparables.
- Límite de 10 repeticiones efectivas: Reynolds et al. 2006 (V). Solo ejercicios de carga
  externa; peso corporal y asistidos se siguen por repeticiones.
- **Comparar solo dentro del mismo `exercise_id`**: la relación reps–%1RM cambia entre
  ejercicios (Nuzzo et al. 2024, V). No mezclar variantes ni sustitutos en tendencias ni
  récords.
- Sin RIR registrado: calcular con las reps hechas y marcar que puede infraestimar. No
  convertir RPE en RIR.

```rust
pub fn e1rm_epley(load_kg: f64, reps: u32, rir: u32) -> Option<f64> {
    let r = reps + rir;
    if load_kg <= 0.0 || reps == 0 || r > 10 { return None; }
    Some(if r == 1 { load_kg } else { load_kg * (1.0 + r as f64 / 30.0) })
}
```

## 3. Cardiorrespiratorio

- FCmáx estimada: **Tanaka** `208 − 0,7 × edad` (preferible a `220 − edad`). Error
  típico de ±10 lpm aprox.: permitir que el usuario introduzca su FCmáx medida, que
  siempre tiene prioridad.
- Zonas por reserva (Karvonen): `FC = FCreposo + %intensidad × (FCmáx − FCreposo)`.
- Test máximos (p. ej. Cooper) solo tras cribado sin riesgo.

## 4. Fuerza-resistencia y funcionalidad

- **Sentadilla en silla 30 s** (Jones, Rikli & Beam 1999): reps completas en 30 s,
  silla ~43 cm, brazos cruzados. Validado sobre todo en mayores.
- **Flexiones**: protocolo y normas del manual ACSM vigente; indicar la variante
  (rodillas o pies) y no mezclar en la tendencia.
- **Prensión manual** (dinamómetro): asociada a mortalidad en estudios poblacionales
  (Leong et al. 2015); es un marcador, no un diagnóstico.

## 5. Composición corporal

- **IMC**: solo como dato poblacional; no distingue masa grasa de magra. Siempre con esa
  advertencia.
- **Cintura/altura**: más informativo que el IMC para riesgo cardiometabólico; regla
  práctica <0,5.
- Fórmulas de pliegues o circunferencias (Jackson-Pollock, Navy): solo si se capturan
  medidas con protocolo; mostrar error estimado y no presentarlas como "grasa real".

## Reglas anti-alucinación

- No inventes tablas normativas ni percentiles. Si la app necesita normas, cita tabla,
  edición y página de la fuente y guárdala como dato versionado.
- Toda fórmula en código lleva comentario con la referencia y el rango de validez.
- Indica siempre la unidad y si el valor es medido o estimado.
- Para comparar dos valoraciones, mismas condiciones (hora, calentamiento, protocolo).
- No uses los resultados para dar consejo médico, de nutrición clínica ni de pérdida de
  peso extrema.

## Ejemplos

- "Hice 100 kg × 5 a RIR 1 en press banca" → e1RM Epley con 6 reps efectivas = 120 kg,
  "estimación".
- "Tengo 40 años, ¿mis zonas?" → FCmáx ≈ 180 lpm (Tanaka), pedir FC en reposo para
  Karvonen y sugerir medir FCmáx real.
- "El usuario marcó dolor en el pecho al hacer ejercicio" → bloquear tests máximos y
  mostrar derivación.

Referencias completas y estado de verificación: [references.md](references.md).
