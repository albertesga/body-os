## Why

Tito pidió acabar la revisión con un code review de todo lo que lleva el PR 38. Han salido 13 fallos, casi todos en Comida:
la lista vuelve a pedir lo ya comprado, una propuesta abierta deshace lo que se cambió después, corregir un alimento pierde lo
que había en casa y «Deshacer» devuelve otra comida distinta de la que se quitó.

## What Changes

- **Compra**: lo guardado en casa deja de estar pendiente aunque de eso no se sepa cuánto hay o la cantidad la fijara el
  usuario; si después hace falta más, se pide solo lo que falta. La pantalla ya no enseña como marcado lo que se guardó.
- **En casa**: cambiar la cantidad desde la ficha conserva la nota, y lo que hay de un alimento corregido sigue contando para
  las comidas ya puestas.
- **Gustos**: «Me da igual» vale también cuando el tipo del alimento gusta o no gusta. Guardar los minutos de un alimento no lo
  convierte en gusto suyo, y al corregirlo solo se lleva los gustos propios.
- **Platos**: una propuesta desaparece si el plato cambia. El gasto máximo se calcula con las mismas reglas que Gasto.
- **Apuntar**: un cuarto de ración sigue siendo un cuarto de ración.
- **Semana**: «Deshacer» devuelve la misma comida, no otra parecida. Repetir y usar plantillas cuentan bien lo puesto.
- **Nutrición**: apuntar dos veces lo mismo actualiza Evolución e Informes las dos veces.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities
- `food-week`: deshacer al quitar una comida.
- `food-pantry`: lo que hay en casa tras corregir un alimento y guardar la compra.
- `food-tastes`: el gusto de un alimento manda sobre el de su tipo.
- `food-dishes`: propuestas abiertas y gasto máximo.
- `food-log`: cantidades en partes de una ración.

## Impact

- **IPC y permisos**: un comando nuevo, `restore_meal`, con su permiso en la ventana principal. Solo acepta el id de una comida
  quitada desde que se abrió la app. `FoodOpinion.level` puede ser nulo y `FoodSheet` lleva `home_note`.
- **Datos**: sin migraciones. `food_preference` ya admitía el nivel `neutral`.
