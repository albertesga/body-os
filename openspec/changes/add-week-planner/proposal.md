## Why

El usuario tiene tres apps separadas (Body OS, Food OS y Learn OS) y quiere planificar la semana en una
sola, con islas de tiempo de esos temas o de otros. Body OS pasa a ser la base de esa plataforma
y conserva su diseño. Hoy su calendario guarda el día de cada entreno, pero no la hora.

## What Changes

- **Pantalla Semana**: de lunes a domingo por horas, con islas que se crean, mueven, alargan,
  marcan como hechas y quitan. Es la primera del menú.
- **Temas**: Cuerpo, Comida, Aprender y Familia de serie, y los que añada el usuario.
- **Entrenos con hora**: las sesiones pendientes del calendario de Body OS aparecen en "Por
  colocar". Al colocarlas reciben hora; la sesión sigue siendo la misma, no se duplica.
- **Proponer semana**: busca huecos libres para lo que falta por colocar. Se ve antes de aceptar.
- **Copiar a la próxima semana** las islas propias.
- La marca visible en la barra pasa a "Plan OS".

## Capabilities

### New Capabilities
- `week-planner`: temas, islas de tiempo, propuesta de semana y copia entre semanas.

### Modified Capabilities
- `app-shell`: Semana como destino nuevo y grupo Cuerpo para los cinco actuales.
- `training-calendar`: hora opcional de una sesión a través de su isla.

## Impact

- **Datos**: migración 0015, solo añade dos tablas (`plan_theme` y `plan_island`). Ninguna tabla
  existente cambia. Una versión anterior de la app no abrirá la base de datos ya migrada.
- **Permisos**: ocho comandos nuevos en la capability `main-window`. Ningún plugin nuevo.
- **Seguridad**: CSP, red y `tauri.conf.json` sin cambios.
- **Datos de salud**: siguen solo en local. Las islas guardan título, hora y nota.
- **Base de la rama**: el rediseño del PR #29, que aún no está fusionado. Este change va después.

## Fuera de alcance

- Traer contenido o datos de Food OS y Learn OS: los tres proyectos siguen creciendo. Comida y
  Aprender son, de momento, temas con islas de título libre.
- Google Calendar: irá en un change propio (`add-mac-calendar-sync`), porque necesita permiso de
  Calendario de macOS y pruebas en un Mac. La semana ya separa las islas de lo que vendrá de fuera.
- Cambiar el nombre del paquete, el identificador o la carpeta de datos de la app.
- Notificaciones y repetición automática de islas.

## Suposiciones

- El tercer tema es Learn OS.
- "Plan OS" es el nombre visible de la plataforma.
- La semana muestra de 06:00 a 24:00 y las islas se ajustan a pasos de 15 minutos.
- Los rangos de la propuesta de semana (duración por defecto, horas preferidas) son convenciones
  de producto, sin referencia verificada.
