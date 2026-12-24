## Why

Tito juega al pádel y quiere trabajar movilidad y pliometría además de fuerza e hipertrofia. El
catálogo no tiene ningún ejercicio de movilidad y solo uno de salto, y las fichas enseñan la
técnica pero no dan consejos.

## What Changes

- **36 ejercicios de movilidad**: caderas, tobillos, columna torácica, hombros y muñecas.
- **29 de pliometría y agilidad**: aprender a caer, saltos a dos y a una pierna, laterales,
  desplazamientos, comba y lanzamientos de balón medicinal. Más `jump-squat`, que cambia de grupo.
- **16 de fuerza e hipertrofia** que faltaban (sentadilla búlgara previa, dominada y fondo con
  lastre, rotación externa con banda, puente a una pierna…).
- Cada ejercicio nuevo lleva dibujo de inicio y final, técnica y tutorial de vídeo comprobado; los
  de movilidad y pliometría, además, **Consejos**. 10 ejercicios que ya estaban ganan tutorial y los 16 que no tenían dibujo lo
  ganan: ya no queda ninguna ficha sin imagen.
- Dos zonas nuevas en la galería, con color propio: **Movilidad** y **Pliometría**.
- Dosis orientativa propia para ambos tipos, sin RIR y con su base.

## Capabilities

### Modified Capabilities
- `exercise-library`: tipos `mobility` y `plyometric`, patrón `jump`, consejos, zonas y dibujos.
- `training-volume`: la movilidad y la pliometría no cuentan como series de volumen.
- `exercise-selection`: tampoco cubren un músculo.
- `muscle-performance`: tampoco lo marcan como entrenado.
- `app-shell`: seis zonas de color.

## Impact

- **Datos**: `data/exercises/catalog.json` e imágenes. Solo se añade: ningún id cambia. Sin
  migraciones. Un comando nuevo de solo lectura, `suggest_routine_items`, que da la dosis inicial de
  los ejercicios que se añaden a una rutina.
- `jump-squat` deja de sumar series semanales a cuádriceps y glúteo (`metric_version` 2 del volumen y de los informes).

## Fuera de alcance

- Crear rutinas, semana tipo, marcas y guías por objetivo: van en changes propios.
- Clips locales de los ejercicios nuevos: no hay ninguno con licencia compatible.

## Suposiciones

- Donde ninguna fuente libre tiene ilustración, el dibujo es propio y se genera con un script.
- Las dosis de movilidad y pliometría son heurísticas, salvo lo que se cite como verificado.
