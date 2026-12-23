## Context

El dominio y los comandos cubren todo el flujo. El problema es de presentación: orden, número
de decisiones y ausencia de imagen. Todo el cambio vive en el frontend.

## Goals / Non-Goals

**Goals:** empezar a entrenar con un clic desde que se abre la app; ver una imagen en cada
sitio donde se nombra un ejercicio; no perder ninguna función ni dato.

**Non-Goals:** reglas de negocio nuevas, cambios en Rust, tema oscuro.

## Decisions

1. **Rutas.** `Screen` pasa a `today | plan | exercises | goals | progress | settings` con
   subvista opcional. `openFromRecommendation` y los enlaces internos se traducen a la nueva
   ruta en un único mapa probado.
2. **Hoy** compone `get_calendar`, `get_plan`, `get_exercise_library`, `list_goals`,
   `get_recommendations` y `get_active_workout`. Si una parte falla, las demás se muestran.
   La sesión de hoy es la entrada de fuerza pendiente con fecha de hoy; si no hay, la próxima.
3. **Onboarding → plan.** Tras `save_user_profile`: `apply_training_plan` y, si no hay patrón,
   `save_weekly_pattern` alternando A/B en los días disponibles. Si algo falla, el perfil queda
   guardado y Hoy ofrece "Crear mi plan". Nunca se ejecuta si ya hay rutinas.
   El reparto usa como máximo 3 días de fuerza, no consecutivos cuando sea posible (criterio
   de producto, sin referencia verificada; el mínimo de 2 ya está en `training-calendar`).
4. **Sesión guiada.** Nueva vista sobre `WorkoutView`; reutiliza guardar, completar, sustituir,
   omitir, temporizador y finalizar. La posición actual se deduce de la primera serie sin
   completar, así que reabrir la app continúa donde estaba. Solo hay una fuente de verdad.
5. **Zonas.** `zoneOf(exercise)` es presentación: patrones de pierna → pierna; si no, el grupo
   del primer músculo principal. El color nunca va solo: siempre acompaña a un nombre.
6. **Demostración.** `ExerciseDemo` alterna inicio y final cada 1,2 s. Con
   `prefers-reduced-motion` se muestran las dos posiciones fijas.
7. **Color y contraste.** Rojo #DA1F2C, azul #1456C8 y verde #0B8A4A con texto blanco;
   amarillo #F7B500 con texto #111. Comprobado con test de contraste AA.
8. **Rust / IPC / capabilities / CSP / migraciones:** ninguno.

## Risks / Trade-offs

- Muchas pantallas cambian a la vez → se entrega por tareas con capturas a 900 y 1440 px.
- Funciones menos visibles (Informes, Importar) → aparecen como accesos con nombre en
  Progreso y Ajustes, y los atajos ⌘1…⌘5 cubren los cinco destinos.
