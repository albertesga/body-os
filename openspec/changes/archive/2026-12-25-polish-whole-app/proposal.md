## Why

Tito pidió revisar y mejorar toda la app antes de fusionar. Usándola pantalla por pantalla han salido fallos que trajo unir
las tres apps y otros que ya estaban: estilos de Aprender que rompen el detalle de un objetivo, búsquedas de alimentos que
enseñan antes las tortitas que el arroz, pantallas que se quedan en un aviso sin vuelta atrás y textos que solo hablan de
entrenar.

## What Changes

- **Estilos**: los de Comida y Aprender dejan de afectar a las pantallas de Cuerpo (detalle y alta de objetivos, discos de la
  barra, vista previa del plan), con un test que lo vigila. Se arregla la rejilla de músculos de «Crear ejercicio».
- **Fallos contenidos**: un error al pintar una pantalla ya no deja la app en blanco, y no poder abrir un objetivo no tapa los demás.
- **Hoy**: recién instalada, ofrece también empezar con Comida y Aprender. El estudio cambia de día a medianoche.
- **Primer arranque y nombre**: la app se presenta como lo que es ahora, y dice Plan OS en todos los avisos y en la ventana.
- **Semana**: sin nada planificado lo dice. Quitar una comida que es un plato propio se puede deshacer.
- **Alimentos**: primero los tuyos y los habituales, y lo que se llama como lo buscado antes que lo que solo lo lleva.
- **Historial, calendario, tarjetas y alimentos**: pasar rápido de semana, cambiar el filtro o pulsar dos veces para ver más ya
  no mezcla resultados.
- **Ajustes**: sus secciones, agrupadas como el menú.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities
- `app-shell`: fallo contenido en una pantalla, Ajustes agrupado y respuestas que llegan tarde.
- `today-screen`: empezar con Comida y Aprender desde Hoy, y el estudio del día.
- `user-profile`: presentación del primer arranque.
- `week-planner`: semana vacía.
- `food-week`: deshacer al quitar un plato propio.
- `food-database`: orden de los resultados.
- `report-export`: nombre del fichero de un informe.

## Impact

- **Datos, permisos y seguridad**: sin cambios. Ninguna tabla, migración, comando ni permiso nuevo.
- **IPC**: `PlannedMeal` lleva además `dish_id`, que ya se conocía en Rust, para poder deshacer.
- **Ventana**: título «Plan OS» y fondo claro, como la app. El nombre del instalador sigue siendo Body OS: cambiarlo dejaría
  dos apps en el ordenador, y eso lo decide Tito.
