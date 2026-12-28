## Why

La Semana ya tiene islas, partidos, entrenos, estudio y comidas, pero cada cosa se coloca por su lado y no hay un momento para
montarla entera. Tito quiere hacerlo de una vez cada inicio de semana, el domingo por la tarde o el lunes por la mañana, en
orden, y retocarla después.

## What Changes

- **Pantalla «Prepara tu semana»**: la semana por horas a un lado y siete pasos al otro: Repetir, Pádel, Lo tuyo, Entrenos,
  Estudio, Comidas y Repaso. Primero lo que tiene hora fija, luego lo que la app propone en los huecos.
- **Repetir**: elegir cuáles de las islas de la semana anterior vuelven a esta.
- **Pádel y Lo tuyo**: añadir lo mismo a varios días de una vez. Lo tuyo trae sugerencias (música, lectura, familia…) y crea el tema si falta.
- **Repaso**: la semana día a día, lo que se solapa, lo que queda sin hora y el tiempo por tema.
- **Aviso en Hoy** el domingo desde las 15:00 (para la semana que viene) y el lunes hasta las 15:00 (para esta).
- En la Semana, el botón «Preparar la semana», en cualquier momento.

## Capabilities

### New Capabilities
- `weekly-prep`: preparación de la semana por pasos.

### Modified Capabilities
- `week-planner`: entrada a la preparación desde la Semana.
- `today-screen`: aviso para preparar la semana.

## Impact

- **Datos, migraciones, permisos y seguridad**: sin cambios. No hay comandos nuevos: usa los de la Semana, Partidos, Comida y Aprender.
- **Interfaz**: `src/features/week/` (la preparación es un modo de la Semana, con su misma cuadrícula), Hoy y las rutas.
- Parte de los PR 42 y 43 (partidos), aún sin fusionar en `main`.

## Suposiciones

- «Música» y lo que no es de un módulo son islas de tiempo, no módulos nuevos.
- No se guarda si una semana está «preparada»: el aviso sale mientras quede algo sin hora o la semana esté vacía. «Ahora no» lo quita hasta
  cerrar la app.
- El aviso está dentro de la app. Una notificación de macOS pediría un permiso nuevo.

## Fuera de alcance

- Notificaciones del sistema, islas que se repiten solas cada semana y revisión de cómo fue la semana anterior.
