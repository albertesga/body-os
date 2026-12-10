---
name: fitness-science
description: Base científica de Body OS sobre ejercicio, fuerza, hipertrofia, resistencia y salud. Úsala cuando haya que justificar una regla, umbral, fórmula o texto de la app con evidencia, responder "¿qué dice la ciencia sobre...?", revisar afirmaciones de contenido, o elegir valores por defecto (volumen, intensidad, frecuencia, descanso, RIR/RPE). Triggers - "evidencia", "estudio", "meta-análisis", "ACSM", "NSCA", "OMS", "posición oficial", "hipertrofia", "fuerza", "volumen semanal", "al fallo", "RIR", "RPE", "¿es verdad que...?".
---

# Fitness science (Body OS)

Convierte evidencia en reglas utilizables por la app, con citas reales y nivel de certeza.
No diseña programas (training-programming), ni tests (fitness-assessments), ni métricas
(performance-analytics): les da el fundamento.

## Jerarquía de evidencia

1. Posiciones oficiales y guías: ACSM, NSCA, OMS.
2. Revisiones sistemáticas y meta-análisis recientes.
3. Ensayos controlados aleatorizados.
4. Estudios observacionales, mecanísticos, opinión experta (decirlo explícitamente).

Si dos niveles chocan, gana el superior salvo que el inferior sea claramente posterior y
de mayor calidad; en ese caso explica la discrepancia.

## Consensos actuales que la app puede usar (adultos sanos)

Fuente principal: ACSM Position Stand 2026 (Currier et al., overview de 137 revisiones).

| Tema | Regla | Certeza |
|---|---|---|
| Frecuencia general | Entrenar fuerza ≥2 días/semana, todos los grandes grupos musculares | Alta |
| Fuerza | Cargas ≥80 % 1RM, 2–3 series por ejercicio y sesión | Alta |
| Hipertrofia | ≥10 series/grupo muscular/semana, relación dosis-respuesta | Moderada-alta |
| Hipertrofia y carga | Similar entre 30 % y 100 % 1RM si el esfuerzo es alto | Moderada |
| Potencia | 30–70 % 1RM, concéntrica a máxima velocidad, volumen bajo-moderado | Moderada |
| Fallo muscular | Opcional; no cambia resultados de forma consistente | Moderada |
| Periodización | Opcional para población general | Moderada |
| Descanso | Evidencia no concluyente para hipertrofia | Baja |
| Equipamiento | Bandas, peso corporal, máquinas y pesos libres son eficaces | Moderada |

Actividad física general (OMS 2020): 150–300 min/semana moderada o 75–150 vigorosa, más
fuerza ≥2 días/semana.

## Cómo responder una pregunta científica

1. Reformula la pregunta en PICO (población, intervención, comparación, resultado).
2. Busca la mejor fuente disponible en `references.md`. Si no está, busca en la web
   (PubMed, PMC, sitio del organismo) y verifica autor, año, revista y DOI/PMID.
3. Responde: conclusión práctica → certeza → población a la que aplica → cita.
4. Si la evidencia es débil o mixta, dilo y propone un valor por defecto conservador y
   configurable por el usuario.

## Reglas anti-alucinación

- **Nunca inventes una cita**, DOI, PMID, autor, año o cifra. Si no puedes verificarla,
  escribe "sin referencia verificada" y no la presentes como hecho.
- Cita solo lo que la fuente dice; no extrapoles de entrenados a sedentarios, de jóvenes
  a mayores ni de hombres a mujeres sin advertirlo.
- Distingue estadísticamente significativo de relevante en la práctica.
- No des consejo médico. Condiciones clínicas, embarazo, lesión, dolor torácico o
  medicación → mensaje de derivación a profesional sanitario (ver fitness-assessments
  para el cribado).
- Marca en `references.md` si una referencia se ha verificado online o es cita clásica
  pendiente de comprobar. No muestres en la UI citas sin verificar.
- Si la evidencia ha cambiado después de 2026-12, prima la fuente más reciente y propone
  actualizar esta skill.

## Ejemplos

- "¿Cuántas series para hipertrofia ponemos por defecto?" → "≥10 series/grupo/semana
  se asocian a más hipertrofia (dosis-respuesta); no es un mínimo obligatorio y más volumen
  da rendimientos decrecientes. Certeza moderada-alta. ACSM 2026; Schoenfeld et al. 2017."
- "¿Obligamos a ir al fallo?" → "No. El fallo es opcional (ACSM 2026; Refalo et al.
  2023). Por defecto, 0–3 RIR en ejercicios de hipertrofia."
- "Texto para la app: 'el cardio mata las ganancias'" → rechazar: la evidencia de
  entrenamiento concurrente no lo respalda en esos términos; proponer redacción matizada
  y citar solo si la referencia está verificada.

Referencias completas y estado de verificación: [references.md](references.md).
