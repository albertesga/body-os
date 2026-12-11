## Context

`App.tsx` enruta 11 pantallas con un estado local (`screen`) y una barra superior. Los
estilos viven en un único `styles.css` (728 líneas) con variables de color pero sin
escala de espaciado ni tipografía. Cada feature define su propia cabecera y márgenes.

## Goals / Non-Goals

**Goals:** navegación que quepa a 900 px; estructura de pantalla única; estados vacíos
con acción; Ajustes en una sola pantalla; tokens reutilizables; evidencia en capturas.

**Non-Goals:** cambiar flujos, comandos, datos o textos de dominio; tema claro; router
con URLs; librería de componentes o de iconos.

## Decisions

1. **Barra lateral agrupada** en vez de barra superior con overflow o menú "Más": con 11
   destinos, los grupos reducen la carga y la columna vertical escala a la pantalla de
   importación. A < 1100 px se pliega a 64 px de iconos (`aria-label` + `title`), porque a
   900 px el mapa ya usa tres columnas y no cabe una barra de 200 px.
   Los botones mantienen su nombre accesible para no romper tests ni lectores de pantalla.
2. **Estructura común por CSS**: las cabeceras existentes (`plan-head`, `settings-head`…)
   se mantienen y comparten padding 24/32, escala del h1 y ancho máximo de lectura
   (`--space-*`, `--fs-*`). Se descartó un componente `PageHeader`: no aportaba nada sobre
   las reglas compartidas y obligaba a reescribir cada pantalla. El h1 puede ser contextual
   (p. ej. "Rutinas de fuerza" en Plan, el mes en Calendario).
3. **Ajustes**: `TrainingSettingsPanel` pasa a ser la sección "Entrenamiento" del menú de
   Ajustes; la ventana vuelve a tener dos filas (contenido + aviso dentro del contenido).
4. **`EmptyState`** con título, texto y acción opcional; las acciones solo navegan (nada se
   crea solo).
5. **Tokens** `--space-1..8`, `--fs-xs..2xl`, `--focus-ring`; se sustituyen valores sueltos
   en las reglas comunes (cabeceras, tarjetas, botones), sin reescribir cada módulo.
6. **Vista previa** en `preview/` con un `index.html` propio: reutiliza los fakes de los
   tests (`src/test/*`), así no duplica datos y no entra en `vite build` (que solo usa el
   `index.html` raíz).

## Risks / Trade-offs

- Cambios de marcado pueden romper tests que buscan textos/roles → se ejecuta la suite
  completa tras cada bloque.
- La prueba visual es con Chromium, no con WebKit de macOS → falta `npm run tauri dev`
  en el Mac de Tito.
