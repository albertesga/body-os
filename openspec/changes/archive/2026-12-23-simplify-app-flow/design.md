## Context

El dominio y los comandos cubren todo el flujo. El problema es de presentación: orden, número
de decisiones y ausencia de imagen. El cambio vive en el frontend, salvo el reparto de días
del plan automático y las reglas de la sesión guiada, que son de negocio y van en Rust.

## Goals / Non-Goals

**Goals:** empezar a entrenar con un clic desde que se abre la app; ver una imagen en cada
sitio donde se nombra un ejercicio; no perder ninguna función ni dato.

**Non-Goals:** otras reglas de negocio nuevas, migraciones, tema oscuro.

## Decisions

1. **Rutas.** `Screen` pasa a `today | plan | exercises | goals | progress | settings` con
   subvista opcional. `openFromRecommendation` y los enlaces internos se traducen a la nueva
   ruta en un único mapa probado.
2. **Hoy** compone `get_calendar`, `get_plan`, `get_exercise_library`, `list_goals`,
   `get_recommendations` y `get_active_workout`. Si una parte falla, las demás se muestran.
   La sesión de hoy es la entrada de fuerza pendiente con fecha de hoy; si no hay, la próxima.
3. **Onboarding → plan.** Tras `save_user_profile` se llama a `apply_training_plan`, que ya
   propone el patrón semanal si no hay ninguno. Si algo falla, el perfil queda guardado y Hoy
   ofrece "Crear mi plan". Nunca se ejecuta si ya hay rutinas.
   El reparto (`propose_strength_days` en `crates/domain`) usa 3 días de fuerza, alternando
   A/B/A, si la disponibilidad deja un día libre entre todos ellos; si no, 2 (criterio de
   producto, sin referencia verificada; el mínimo de 2 ya está en `training-calendar`).
4. **Sesión guiada.** Nueva vista sobre `WorkoutView`; reutiliza guardar, completar, sustituir,
   omitir, temporizador y finalizar. La posición actual se deduce de la primera serie sin
   completar, así que reabrir la app continúa donde estaba. Solo hay una fuente de verdad.
5. **Zonas.** `zoneOf(exercise)` es presentación: patrones de pierna → pierna; si no, el grupo
   del primer músculo principal. El color nunca va solo: siempre acompaña a un nombre.
6. **Demostración.** `ExerciseDemo` alterna inicio y final cada 1,2 s. Con
   `prefers-reduced-motion` se muestran las dos posiciones fijas.
7. **Color y contraste.** Rojo #DA1F2C, azul #1456C8 y verde #0A8445 con texto blanco;
   amarillo #F7B500 con texto #111. Comprobado con test de contraste AA.
8. **Rust:** reparto de días (punto 3); `carry_over`, que pasa los valores de la serie hecha a las
   siguientes no tocadas (así el borrador guardado es la única fuente para la guiada y la lista);
   `completed_values`, que lleva a la última serie hecha el dolor apuntado en una sin terminar, y la
   misma regla en SQL al cerrar. Ningún comando cambia de firma; `PlanOverview` y `RoutineView`
   ganan campos.
   **IPC / capabilities / CSP / migraciones:** ninguno.

## Risks / Trade-offs

- Muchas pantallas cambian a la vez → se entrega por tareas con capturas a 900 y 1440 px.
- Funciones menos visibles (Informes, Importar) → aparecen como accesos con nombre en
  Progreso y Ajustes, y los atajos ⌘1…⌘5 cubren los cinco destinos.
