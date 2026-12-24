## Why

Tito pide mejorar las fichas de los ejercicios importantes para pádel y pliometría, "idealmente añadir
vídeos y cosas técnicas para hacerlo bien". Hoy tienen tres pasos cortos y dos dibujos fijos, no dicen
qué suele salir mal, y parte de los tutoriales está en inglés o falta.

## What Changes

- **Clips propios** en bucle y sin conexión para los 30 ejercicios de pliometría: el muñeco de Body OS
  recorre el movimiento completo con el nombre de cada fase ("Baja rápido", "Salta con todo", "Cae suave").
- **Bloque "Hazlo bien"** en la ficha de toda la pliometría y de todos los ejercicios de la guía de
  pádel: errores típicos con su corrección, cómo saber que sale bien, cuándo subir de nivel y, si
  procede, para qué sirve en la pista.
- **Técnica por fases** reescrita en la pliometría: colocación, impulso, vuelo y caída.
- **Tutoriales**: ocho pasan de inglés a español y tres ejercicios que no tenían vídeo lo tienen.
- **Corrección**: el salto de reacción (split step) decía que hay que caer cuando golpea el rival; se
  despega alrededor del golpe y se cae cuando ya se ve la bola.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `exercise-library`: bloque "Hazlo bien" y su validación.
- `exercise-videos`: clips propios con fases y licencia CC BY-SA 4.0 en clips.

## Impact

- **Catálogo**: campo opcional `coaching`; versión 4. No cambia ningún id ni dato del usuario; sin migraciones.
- **Rust**: tipo `Coaching`, validación, y 30 clips más incrustados (unos 3 MB).
- **UI**: `ExerciseDemo`. La sesión guiada muestra los clips sin cambios.

## Suposiciones

- "Importantes para pádel" = los que usa la guía de pádel.
- Los tutoriales se eligen por título, canal y permiso de inserción (oEmbed): Claude no puede verlos.
- Las indicaciones técnicas son criterio práctico: la ficha sigue diciendo "Sin fuente verificada"
  donde no la hay. Dos fuentes se añaden a `fitness-science/references.md`.
