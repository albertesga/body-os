## Why

Food OS ya está listo y el usuario quiere que Comida sea el primer módulo que se une a la plataforma.
Hoy la semana reserva tiempo para comer, pero no sabe qué se come, no hace la compra y obliga a abrir otra app.

## What Changes

- **Grupo Comida en el menú**: Recetas, Compra y Nutrición. Hoy y Semana pasan a ser comunes y quedan
  arriba, sin repetirse por módulo.
- **Un solo Hoy**: arriba, lo siguiente que toca, sea una comida o el entreno; debajo, el día en orden
  de hora.
- **Comidas en la Semana**: cada comida planificada se ve a su hora con el color de Comida, se mueve
  igual que una isla y un botón rellena las que faltan con recetas aptas.
- **Recetas** (627) con foto, ficha, preferidas y descartadas, y **cocinar paso a paso**.
- **Compra** de la semana por secciones, con lo comprado marcado.
- **Nutrición**: energía y proteína de la semana frente al objetivo.
- **Traer los datos de Food OS**: una copia de su base de datos, sin tocar la original.
- **Motor de Food OS** como crate `crates/food`, sin Tauri, con sus pruebas.

## Capabilities

### New Capabilities
- `food-setup`: alta de Comida, objetivo diario y copia de los datos de Food OS.
- `food-recipes`: recetas, preferencias, restricciones y modo cocina.
- `food-week`: comidas planificadas, propuesta y registro de lo comido.
- `food-shopping`: lista de la compra de la semana.
- `food-nutrition`: energía y proteína por día frente al objetivo.

### Modified Capabilities
- `app-shell`: Hoy y Semana comunes, grupos Cuerpo y Comida, y nueve atajos.
- `today-screen`: lo siguiente que toca y el día en orden.
- `week-planner`: las comidas ocupan sitio y cuentan en el tiempo de Comida.
- `user-profile`: un solo perfil para los dos módulos.
- `image-credits`: autores de las fotos y vídeos de recetas.

## Impact

- **Datos**: base nueva `food.sqlite3` junto a la actual, con las 12 migraciones de Food OS. La base de
  Cuerpo no cambia de versión. Unos 70 MB tras importar los alimentos (medido: 72 MB).
- **Lectura fuera de la carpeta de la app**: solo
  `~/Library/Application Support/app.foodos.desktop/food-os.sqlite3`, en modo lectura y si el usuario lo pide.
- **Permisos**: 24 comandos nuevos en `main-window`. Ningún plugin nuevo.
- **Seguridad**: CSP, red y `tauri.conf.json` sin cambios.
- **Dependencias**: `good_lp` con `microlp` (Rust puro) para ajustar raciones. El resto ya está.
- **Tamaño**: 16 MB de fotos, 24 MB de vídeos y 14 MB de alimentos USDA, en el repo y en la app.
- **Base de la rama**: PR #30, que va sobre el #29. Origen del código: `food-os` en `2aeb696` (PR #19,
  sin fusionar allí).

## Fuera de alcance

Va en un change posterior, `add-food-tools`; sus datos se conservan en la copia aunque aún no se vean:

- Constructor de platos, generador, plantillas y planificador avanzado.
- Despensa, precios y cocina por lotes.
- Base de alimentos y alimentos propios, niveles de gusto por alimento.
- Registrar comidas libres y corregir registros antiguos.
- Informes, exportación e importación de Food OS.
- Ajustar el objetivo según el entreno del día (regla de Food OS, siempre configurada por el usuario).

Aprender y Google Calendar siguen fuera.

## Suposiciones

- Desde este change, lo nuevo de Comida se desarrolla aquí. `food-os` queda como está.
- Una comida ocupa 30 minutos en la semana (convención de producto, sin referencia). El tiempo de
  cocinar se ve en la ficha; quien quiera reservarlo crea una isla.
- El peso y las medidas se siguen registrando en Cuerpo.
