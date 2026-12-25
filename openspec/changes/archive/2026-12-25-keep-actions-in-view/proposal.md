## Why

Tito no ha visto el botón de traer sus datos de Food OS: «creo que me queda demasiado abajo». La ventana pide 900 px de alto,
más de lo que cabe en la pantalla de un portátil, así que lo que está pegado abajo queda detrás del Dock. Además, Hoy no dice
que esos datos están ahí si ya se ha entrenado alguna vez. Al repasar las pantallas con ese tamaño, en 25 el botón que
termina la tarea queda fuera de la vista. También ha pedido que la app sea más sencilla de usar.

## What Changes

- **Ventana**: se abre como mucho del tamaño de la zona libre de la pantalla, sin quedar detrás del Dock ni de la barra de menús.
- **Traer los datos**: si en el equipo hay datos de Food OS o de Learn OS y esos módulos están sin configurar, Hoy lo dice
  arriba y los trae con un botón, los dos a la vez. En Comida, el botón va debajo de la explicación y no al pie de la pantalla.
- **Guardar a la vista**: el botón que termina un formulario se queda pegado abajo mientras se rellena, en la Semana, las capas,
  Ajustes, el alta de Aprender, los objetivos y los ejercicios propios.
- **Hoy en un portátil**: lo que toca y el día, con sus horas, se ven sin bajar.
- **Ajustes de Comida y de Aprender**: en apartados, en vez de una página de cuatro pantallas de alto.
- **Crear un ejercicio**: basta con el músculo principal; el resto de músculos queda plegado.
- **Crear un objetivo**: empieza por una cifra propia y explica cada tipo; los retos de la lista ya están en su galería.
- **Proponme un plato**: al pedir propuestas, se ven.
- **Objetivo abierto**: «Entrenar la fase» va arriba, bajo el título, y la app dice «meta» donde decía «target».
- **Informes**: guardar el fichero y cambiar de periodo van antes del informe, no después.
- **Plan**: se titula «Tu plan», para no confundirlo con la Semana.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities
- `app-shell`: ventana que cabe, botón de terminar a la vista y apartados en Ajustes.
- `today-screen`: traer los datos de las otras apps y el día a la vista.
- `food-setup`: dónde está el botón de traer los datos.
- `exercise-library`: crear un ejercicio con el músculo principal.
- `goals`: crear un objetivo a medida.
- `food-dishes`: propuestas a la vista.
- `user-profile`: opciones del primer arranque sin recortar.

## Impact

- **Datos, migraciones, permisos y seguridad**: sin cambios. Los comandos de traer los datos son los que ya había.
- **Configuración**: `preventOverflow` en la ventana de `tauri.conf.json` (Tauri 2.13).
- **Interfaz**: `src/app/*.css`, Hoy, Ajustes, Semana y los formularios citados.
- No toca el calendario (PR 39) ni el contenido (recetas, ejercicios, retos y temas), que van en otros hilos.
