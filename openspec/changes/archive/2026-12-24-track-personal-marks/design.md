## Context

El progreso de un ejercicio se calcula con las series de los entrenamientos cerrados
(`exercise_progress`). De ahí salen la tarjeta de 1RM estimado, el estado de los objetivos y el informe.

## Decisions

- **Una marca es una serie hecha, sin entrenamiento alrededor.** Tabla propia `exercise_mark` en vez de un
  entrenamiento ficticio, que ensuciaría historial, volumen, calendario y adherencia.
- **Un solo sitio para "Mis marcas"**: sustituye al bloque "Tus ejercicios" de Progreso. Los entrenamientos
  también dan marcas, así que casi nunca hace falta apuntar nada.
- **Qué es "mejor marca"** depende de cómo se registra el ejercicio, y se dice: más peso (a igual peso, más
  repeticiones), más repeticiones (a iguales, más lastre) o más tiempo (a igual, más peso). No se comparan
  "80 × 8" y "90 × 1" entre sí: se enseñan tal cual, y el 1RM estimado va aparte y marcado como estimado.
- **Dominadas, chin-ups y fondos pasan a peso corporal en el catálogo.** Figuraban como carga externa, así
  que el entrenamiento guiado exigía un peso para seguir y con 20 kg de lastre salía un 1RM de 23 kg. El
  lastre sigue siendo opcional y, cuando lo hay, progresa como cualquier carga y se compara con sesiones
  con lastre.
- **Bandas y balones no son carga externa** (`is_external`): sus kilos no dan un 1RM ni son obligatorios.
- **Objetivos de 1RM ya guardados en dominadas o fondos**: se quedan sin valor actual. No se borran ni se
  archivan solos; se pueden archivar en Objetivos.
- **"Empezaste con…"** enseña la primera marca tal cual, sin restar valores que no son comparables.
- **Las marcas de un mismo día son un solo punto** del gráfico, distinto del entrenamiento de ese día.
- **Las marcas entran en `get_exercise_progress`**, así que la tarjeta de 1RM, la tendencia, los objetivos y
  el informe coinciden con el gráfico. Los consejos sobre el entrenamiento (`recommend`) y "Comparar
  periodos" siguen mirando solo entrenamientos: citan sesiones concretas y cuentan frecuencia. El de
  objetivo parado sí ve las marcas, porque mira el avance del objetivo.
- **El objetivo usa el registro más reciente, no el mejor**, como ya definía `performance-targets`: una marca
  de hace dos años no lo da por alcanzado, y apuntarla con su fecha no lo mueve.
- **Dolor, nota y RPE no se piden**: una marca se apunta en segundos. El RIR es opcional porque mejora la
  estimación; sin él se avisa, como en los entrenamientos.
- **No se anima a probar máximos**: el formulario dice que se apunta lo ya hecho y que una serie de varias
  repeticiones también vale. No propone cargas mayores que la mejor marca guardada.
- **Quitar una marca** es inmediato y se puede deshacer mientras no se salga de la pantalla.

## Risks

- Un valor mal escrito (800 kg) dispararía la mejor marca y los objetivos → límites en Rust, y la marca se
  puede corregir o quitar desde la misma lista.
