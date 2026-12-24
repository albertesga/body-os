## Why

El usuario quiere decir sus marcas con facilidad y ver cómo evolucionan en cada ejercicio. Hoy una marca solo
existe si se registra un entrenamiento entero; no hay forma de apuntar "80 kg × 5" suelto, y la evolución
de un ejercicio por tiempo no tiene gráfico.

## What Changes

- "Apuntar marca" en Progreso y en la ficha de cada ejercicio: se toca el ejercicio, se ajusta con − y + y
  se guarda. Vale para kilos y repeticiones, para repeticiones sin carga y para segundos.
- "Mis marcas" en Progreso: un dibujo por ejercicio con la mejor marca, venga de un entrenamiento o
  apuntada a mano, y con cuál se empezó. Debajo, la evolución del elegido y sus marcas, que se pueden
  corregir o quitar.
- Las marcas apuntadas cuentan en la evolución del ejercicio, en su 1RM estimado y en los objetivos. No
  cuentan como entrenamiento: ni volumen, ni sesiones, ni consejos.
- Gráfico propio para ejercicios por tiempo, y otro para el lastre en los de peso corporal.

## Impact

- Specs: `personal-marks` (nueva), `strength-estimation`, `performance-dashboard`, `exercise-library`.
- Datos: migración 0016, solo añade la tabla `exercise_mark`.
- Código: `crates/domain/src/workout/{marks,progress}.rs`, `crates/storage/src/marks.rs`,
  `src-tauri/src/marks.rs` y `dashboard.rs`, `src/features/marks`, `src/features/progress`,
  `src/features/exercises/ExerciseSheet.tsx`. Tres comandos nuevos: `list_exercise_marks`,
  `save_exercise_mark` y `delete_exercise_mark`.
