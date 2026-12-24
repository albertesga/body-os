## Context

`create_routine` crea con un solo ejercicio y `save_routine_version` guarda la lista entera ya validada en
Rust. `suggest_routine_items` da la dosis por tipo.

## Goals / Non-Goals

- Crear una rutina de cinco ejercicios con siete toques y sin teclado.
- No añadir reglas en la interfaz: límites y dosis siguen en Rust.

## Decisions

1. **Un constructor para todo** (`RoutineBuilder`): crear, editar y, en el siguiente change, cambiar un
   solo día. Recibe la lista y devuelve la lista; no sabe dónde se guarda.
2. **`ExercisePicker` aparte**: buscador, zonas y cuadrícula. Lo reutilizan el constructor y las marcas.
3. **Repeticiones como rango**: − y + mueven el rango entero (8–12 → 9–13); mínimo y máximo por separado
   quedan en "Ajustar". En segundos, de 5 en 5.
4. **`NewRoutineInput.items`** sustituye a `first_exercise_id`. Copiar y variante no cambian.
5. **Quitar = archivar**. El historial y las sesiones hechas se conservan. "Deshacer" la recupera, pero no
   la devuelve a la semana, y el aviso lo dice.

## Risks / Trade-offs

- Quitar A o B deja la semana por debajo del mínimo de dos sesiones: el aviso de la semana ya lo cuenta.
