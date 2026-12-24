# Diseño

## Principios
1. Primero una imagen y una frase; después una acción; lo técnico, plegado y completo.
2. Nada de lo que hoy se puede consultar desaparece: cambia de sitio.
3. Se reutilizan las piezas de la primera iteración (`ExerciseArt`, `ExerciseMotion`,
   `LoadedBar`, `tile`, `split`, `fold`, color por zona) en vez de crear otras.

## Decisiones
- **Sin reglas nuevas en el frontend.** Lo que se muestra sale de comandos existentes. La figura de
  Progreso usa `regions[].activity` de `get_dashboard`: colorea por zona los músculos `trained` o
  `assessed`; no usa series ni intensidad de color (`body-map`, capa de rendimiento).
- **Último valor en Medirte**: se toma de las tarjetas de `get_dashboard("all")` cuyo origen es
  evaluación. Si falla, la pantalla funciona sin valores.
- **Ilustración de una categoría, objetivo, equipo o día**: un ejercicio representativo fijado en
  el frontend (`src/shared/pictures.ts`), con test de que todos los ids existen en el catálogo y
  tienen imagen. Es decorativa y no afirma nada sobre el ejercicio.
- **Imagen de un entrenamiento registrado**: el primer ejercicio con series. `WorkoutSummary` trae
  nombres, no ids: se busca por nombre en la biblioteca y, si no está, se ve el nombre.
- **Alta y Ajustes comparten los cuatro pasos**: las tarjetas valen para ambos; el alta añade la
  pantalla partida y la pregunta. Los nombres accesibles de campos y opciones no cambian.
- **Duración máxima**: el alta pide la preferida con botones (30, 45, 60, 75 y 90 min) o a mano, y
  deja la máxima en "Más detalles" con el valor por defecto actual. Si la preferida supera la
  máxima, elegir un botón sube la máxima hasta igualarla para no dejar un error escondido.
- **Error en un campo plegado**: el pliegue se abre solo.
- **Decisiones de un consejo**: mismas tres decisiones guardadas (`accepted`, `ignored`,
  `dismissed`); cambian los rótulos a "Lo tendré en cuenta", "Ahora no" y "No me sirve".
- **Informes**: abrir uno guardado no recalcula nada; abrir el último al entrar es una lectura.
- **Detalles plegados** con `<details>`: accesibles con teclado, sin estado propio.

## Riesgos
- Esconder demasiado: cada pliegue dice qué contiene, y las advertencias de salud y "no es un
  diagnóstico" quedan siempre a la vista.
- Muchos tests dependen de nombres accesibles: se conservan salvo los que cambia esta spec.
