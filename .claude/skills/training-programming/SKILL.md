---
name: training-programming
description: Diseño y progresión de programas de entrenamiento en Body OS - objetivos (fuerza, hipertrofia, potencia, salud, resistencia), divisiones semanales, series, repeticiones, cargas, RIR/RPE, progresión, descargas y ajustes por equipamiento o tiempo. Úsala al generar o revisar un plan, una sesión, una regla de progresión automática o la lógica que adapta cargas. Triggers - "programa", "rutina", "plan de entrenamiento", "split", "mesociclo", "periodización", "progresión", "descarga", "deload", "series y repeticiones", "doble progresión", "autorregulación", "cuánto peso subo".
---

# Training programming (Body OS)

Convierte el perfil del usuario en un plan y define cómo progresa. Usa ids de
exercise-library si existe; si no, nombres comunes y marca `exercise_id: null`.
Los fundamentos están en fitness-science; aquí se aplican.

## Entradas necesarias (preguntar si faltan)

objetivo principal, nivel (principiante <6 meses, intermedio, avanzado), días/semana,
minutos/sesión, equipamiento, limitaciones declaradas, resultado del cribado de
fitness-assessments (si hay riesgo → no generar plan intenso, derivar).

## Valores por defecto (adultos sanos)

Carga, series de fuerza, volumen de hipertrofia y frecuencia mínima según ACSM Position Stand
2026 (ver fitness-science/references.md). Repeticiones, RIR y frecuencia por grupo son
heurística.

| Objetivo | Carga | Series | Reps (heur.) | Esfuerzo (heur.) | Frecuencia |
|---|---|---|---|---|---|
| Fuerza | ≥80 % 1RM | 2–3/ejercicio y sesión | 3–6 | 1–3 RIR | ≥2 sesiones/sem |
| Hipertrofia | 30–100 % 1RM con esfuerzo alto | ≥2/ejercicio; ≥10/grupo/sem (dosis-respuesta) | 6–20 | 0–3 RIR | ≥2 sesiones/sem |
| Potencia | 30–70 % 1RM, máx. velocidad | volumen bajo-moderado (reps × series ≤24) | 3–6 | lejos del fallo | ≥2 sesiones/sem |
| Salud general | moderada | 2–3 | 8–15 | 2–4 RIR | ≥2 sesiones/sem, todos los grandes grupos |

Menores de 18 años: la ACSM 2026 solo cubre adultos; no aplicar cargas ≥80 % 1RM por
defecto, usar la tabla general y derivar.

Los rangos de repeticiones son convenciones prácticas dentro de lo que permite la
evidencia, no umbrales fisiológicos estrictos. Mostrarlos como editables.

## Lo que dice y no dice la ACSM 2026 (leído el 2026-12-10, PMC12965823)

Dice: ≥2 sesiones/semana con todos los grandes grupos; fuerza con ≥80 % 1RM, 2–3 series por
ejercicio y sesión y los ejercicios de fuerza al inicio; hipertrofia con más volumen (≥10
series/semana, dosis-respuesta) y ≥2 series por ejercicio; potencia con 30–70 % 1RM y máxima
velocidad intencional; el fallo no mejora de forma consistente fuerza, hipertrofia ni
potencia; la progresión y la periodización no son imprescindibles para obtener beneficios.

No dice: rangos de repeticiones, descansos (sin diferencias en fuerza entre <1 y >1 min),
duración de sesión, recuento de series indirectas, reglas de progresión, descargas ni pautas
para combinar con otros deportes (datos insuficientes sobre entrenamiento concurrente).
**No exige sesiones de cuerpo completo.** Todo eso se etiqueta como heurística.

## Plan A/B de Body OS (decisión de producto de Tito, prompt 3)

- Workout A: empuje horizontal, tracción vertical, dominante de rodilla, flexión de rodilla,
  pantorrilla, accesorio opcional.
- Workout B: extensión de cadera, empuje horizontal o vertical, tracción horizontal,
  extensión de rodilla, pantorrilla, hombros o brazos, core.
- Huecos definidos por patrón **y** músculo principal (`crates/domain/src/plan/slots.rs`),
  porque `isolation-lower` mezcla curl femoral, extensión y gemelo.
- Selección del usuario primero (referencia > secundario > alternativa); si falta, propuesta
  compatible con equipamiento y nivel, marcada «propuesto», sin tocar la selección.
- RIR objetivo nunca 0 por defecto; descansos 150 s principales / 90 s accesorios (heurística).
- Volumen: directas (principal) e indirectas (secundario) siempre por separado; ponderada con
  factor configurable (0,5) como convención del producto.

## Divisiones según días

- 2–3 días: cuerpo completo.
- 4 días: torso/pierna o cuerpo completo ×4.
- 5–6 días: torso/pierna + extra, o empuje/tirón/pierna.
Cada sesión: 1–2 multiarticulares primero, luego accesorios. Cubrir todos los patrones
principales a lo largo de la semana.

## Progresión

1. **Doble progresión** (por defecto): rango 8–12. Al completar todas las series en el
   tope del rango con el RIR objetivo, subir carga el menor incremento disponible
   (p. ej. +2,5 kg multiarticular de tren inferior, +1–2,5 kg superior, o el mínimo del
   equipo) y volver al fondo del rango.
2. **Autorregulación por RIR**: si el RIR real es ≥2 por encima del objetivo en todas las
   series, subir; si es ≥2 por debajo, mantener o bajar ~5 %.
3. **Estancamiento** (sin mejora en e1RM o reps en 3 sesiones del mismo ejercicio):
   revisar sueño/adherencia, cambiar variante o rango, o proponer descarga.
4. **Descarga**: opcional; reducir volumen ~40–50 % una semana cada 4–8 semanas o
   cuando la fatiga reportada sea alta. Es una heurística, no un requisito científico.

Toda regla automática debe ser **explicable** al usuario ("subimos 2,5 kg porque hiciste
3×12 a RIR 2").

## Formato de salida

```json
{
  "program_id": "uuid",
  "goal": "hypertrophy",
  "weeks": 6,
  "days": [
    { "day": 1, "name": "Torso A",
      "items": [
        { "exercise_id": "barbell-bench-press", "sets": 3, "reps": [8, 12],
          "target_rir": 2, "rest_s": 120, "progression": "double" }
      ] }
  ],
  "rationale": "Texto breve con la justificación y las fuentes"
}
```

## Reglas anti-alucinación y seguridad

- No inventes porcentajes "óptimos" con más precisión de la que da la evidencia.
- No prescribas a menores, embarazadas ni personas con patologías: mensaje de
  derivación y, como mucho, plan genérico de baja intensidad si el producto lo permite.
- Nunca aumentes carga y volumen a la vez en la misma semana de forma automática.
- No uses nombres de métodos comerciales con marca registrada como si fueran del
  producto.
- Comprueba que el volumen semanal resultante por grupo cuadra con el objetivo antes de
  devolver el plan (sumar series por grupo según exercise-library/muscles.md).

## Ejemplos

- "Intermedio, 4 días, gimnasio completo, hipertrofia" → torso/pierna ×2, 12–16
  series/grupo/sem, doble progresión, RIR 1–3, justificación con ACSM 2026.
- "Principiante, 3 días, en casa con bandas" → cuerpo completo, 2 series, 10–15 reps,
  RIR 3, progresión por reps y por banda.
- "Llevo 3 semanas sin subir en sentadilla" → revisar datos, sugerir variante o descarga,
  explicando el porqué.

Referencias completas y estado de verificación: [references.md](references.md).
