## Why

En uso real la app resulta compleja y poco visual (2026-12-23). Revisión de las pantallas:

- Hay 12 destinos en el menú y ninguno dice qué hacer hoy. Inicio abre un mapa con filtros.
- Al acabar el onboarding no hay plan: hay que ir a Plan, generarlo, aplicarlo y luego ir a Calendario.
- Entrenar muestra todos los ejercicios a la vez, con tablas y campos pequeños.
- Las ilustraciones (100 de 116 ejercicios) solo se ven al abrir una ficha.
- El rediseño anterior (`refine-app-shell-and-design`) ordenó el menú sin quitar pasos.

Referencia visual aprobable: `body-os-prototype/` (prototipo navegable).

## What Changes

- **5 destinos** en vez de 12: Hoy, Plan, Ejercicios, Objetivos y Progreso, más Ajustes al pie.
  Calendario entra en Plan. Historial, Evaluación, Informes, Recomendaciones y el mapa de
  rendimiento entran en Progreso. Importar entra en Ajustes. No se borra ninguna función.
- **Hoy**: la sesión que toca, un botón "Empezar", sus ejercicios ilustrados, la semana, el
  objetivo principal y un solo consejo.
- **Onboarding → plan listo**: al terminar se genera el plan y el patrón semanal con los
  comandos que ya existen, y se abre Hoy.
- **Entrenamiento guiado**: un ejercicio a pantalla completa cada vez, con su demostración,
  dos números grandes, "Serie hecha" y descanso automático. La vista de lista sigue
  disponible para reordenar y editar.
- **Ejercicios como galería** ilustrada por zonas (empuje, tirón, pierna, core), con el mapa
  corporal como filtro.
- **Objetivos como catálogo visual** de retos y el camino por fases.
- **Lenguaje visual nuevo**: fondo claro, cuatro colores de disco olímpico (uno por zona),
  tipografía Archivo empaquetada (OFL) y la barra cargada como indicador de progreso.
- Textos más cortos. Las bases científicas, reglas y avisos siguen a un clic ("Por qué").

## Capabilities

### New Capabilities
- `today-screen`: pantalla de inicio con la sesión de hoy y el siguiente paso.
- `guided-workout`: sesión guiada ejercicio a ejercicio.

### Modified Capabilities
- `app-shell`: 5 destinos, colores por zona y animación reducida.
- `performance-dashboard`: deja de ser la pantalla de inicio y pasa a Progreso.
- `user-profile`: el onboarding termina con el plan creado.
- `goals`: la pantalla añade el catálogo visual de retos.
- `training-calendar`: el patrón propuesto usa 3 días cuando caben sin ser consecutivos; los textos
  de la semana se simplifican.
- `training-plan`: el plan guardado incluye avisos de salud, huecos y ejercicios sin sitio.
- `workout-logging`: la serie hecha se propone en las siguientes; el dolor se conserva al cerrar.

## Impact

- Frontend: `src/app/`, pantallas de `src/features/`, estilos y tests.
- Rust: días del patrón propuesto (`calendar.rs`), avisos y huecos en `PlanOverview` (`plan.rs`),
  propuesta de la serie siguiente y dolor de series sin terminar (`workout`), y "Empezar" desde una
  rutina usa la sesión pendiente de hoy en vez de crear otra.
- Fuente nueva en el paquete (Archivo, SIL OFL 1.1), servida desde `'self'`.
- Sin migraciones, comandos nuevos, permisos ni cambios de CSP. Los datos guardados no cambian.

## Fuera de alcance

- Vídeos (`add-exercise-videos`) y contenido nuevo (`expand-exercises-and-goals`).
- Cambios en fórmulas, reglas de progresión, textos de salud o informes exportados.

## Suposiciones

- Un solo tema, claro. El tema oscuro queda para otro cambio si se echa de menos.
- Los nombres guardados ("Workout A") no se tocan; la interfaz los muestra como "Sesión A".
- Se mantiene la regla de no usar puntos, rachas, insignias ni rankings.
