## Context

`PrescriptionKind` decide la dosis orientativa y ya distingue los isométricos (segundos). El mapa
muscular y el volumen dependen de `participation`, que describe motores del movimiento.

## Goals / Non-Goals

- Encontrar movilidad y pliometría en un toque y saber cómo hacerlas.
- No falsear el volumen de fuerza ni proponer saltos a quien no los ha pedido.

## Decisions

1. **Dos tipos nuevos (`mobility`, `plyometric`), no una tabla aparte.** Viven en la misma
   biblioteca, sirven en rutinas y sesiones y se registran igual. El tipo decide la zona de color;
   el patrón sigue diciendo el gesto (un lanzamiento de balón es `rotation` y `plyometric`).
2. **Patrón `jump`** para saltos y rebotes. Los desplazamientos siguen en `locomotion`.
3. **Tiempo o repeticiones según `tracking`.** Un isométrico siempre va en segundos; en movilidad y
   pliometría lo dice cada ficha. La regla está en Rust (`Exercise::is_timed`).
4. **Participación en movilidad**: `primary` es el músculo que se estira o la zona que se mueve, y el
   texto de función lo dice. Así el filtro por músculo encuentra el estiramiento de isquios.
5. **Volumen y cobertura**: ambos tipos se excluyen por tipo, no por músculo. El volumen semanal sube
   a `metric_version` 2.
6. **Prudencia**: toda la pliometría lleva `only_on_request`; ni ella ni la movilidad se proponen para
   subir volumen ni para huecos del plan.
7. **Dibujos propios**: `scripts/exercise-media/figures.py` pinta un maniquí de línea a partir de
   ángulos articulares y usa el mismo formato (480 × 480 WebP) y licencia (CC BY-SA 4.0) que el resto
   de la carpeta. Los dos fotogramas comparten encuadre.
8. **Consejos** (`tips`): 2 o 3 frases con el error típico, cómo hacerlo más fácil o cuándo usarlo.
   Obligatorios en los dos tipos nuevos, opcionales en el resto.

9. **Dosis inicial en Rust**: el editor de rutinas pide la dosis de cada ejercicio que se añade o cambia
   (`suggest_routine_items`) en vez de usar valores fijos de la interfaz.
10. **Fecha de los tutoriales**: `reviewed_on` es la de los datos de YouTube que se consultaron; algunas
    son de una copia guardada, anterior al día en que se añadió el ejercicio.

## Evidencia

- Estiramiento estático corto (≤60 s por músculo) apenas resta fuerza; más largo sí resta (Chaabene et al.
  2019, revisión). Base verificada del máximo de 60 s.
- Entre fuerza y estiramiento no hay diferencia significativa en la mejora del rango (Afonso et al. 2021,
  11 estudios heterogéneos, varios con alto riesgo de sesgo).
- Flexibilidad: 60 s en total por ejercicio, dos o más días por semana (Garber et al., ACSM 2011).
- Potencia con cargas: repeticiones × series ≤24 (ACSM 2026). Es solo contexto: aplicar ese techo a los
  saltos es heurística y así se etiqueta.
- El resto de valores son heurísticas y se etiquetan así.

## Risks / Trade-offs

- Los saltos cargan tendones: requisitos previos en cada ficha, orden de menos a más y aviso de parar
  con dolor. No hay cribado nuevo: el que existe sigue aplicando.
- Los tutoriales son de terceros y pueden desaparecer: la ficha sirve igual sin ellos.
