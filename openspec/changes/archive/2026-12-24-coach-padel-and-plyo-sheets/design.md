## Context

El catálogo ya admite `clip` y `tutorial`, y `figures.py` dibuja un muñeco en 3D a partir de posiciones.

## Goals / Non-Goals

- Que se vea y se entienda cómo hacerlo bien sin salir de la ficha ni leer un manual.
- No se añaden ejercicios, pantallas ni red.

## Decisions

- **Animar el muñeco propio** en vez de buscar clips: no hay fuentes libres fiables de saltos (se
  descartaron en `add-exercise-videos`). `animate.py` interpola las posiciones de `motions.py`: los
  pies apoyados no resbalan y el vuelo frena arriba y acelera abajo.
- **`coaching` en un solo objeto**: `mistakes` (2 o 3 pares `wrong`/`fix`), `check`, `advance` y
  `on_court` opcional. Obligatorio en pliometría; en el resto, opcional.
- **Los consejos siguen igual**: `tips` es lo práctico; `mistakes`, lo que sale mal.
- **Licencia CC BY-SA 4.0** permitida en clips, la misma de los dibujos propios.

## Risks / Trade-offs

- La app crece unos 3 MB. Cada clip sigue limitado a 300 KB.
- El muñeco simplifica: el tutorial sigue disponible para ver a una persona.
