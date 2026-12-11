## Why

Revisión final de la app (2026-12-11, datos simulados en el navegador, 900 y 1440 px):
build, tests (177 frontend, 659 Rust), clippy, OpenSpec y CI de `main` pasan, pero la
interfaz tiene fallos de uso y de coherencia que no detectan los tests:

- **Navegación**: 11 botones en una barra superior. A 900 px se salen por la derecha
  (Informes, Recomendaciones y Ajustes quedan ocultos tras un scroll horizontal sin pista).
- **Ajustes**: el panel de entrenamiento (unidad e incrementos) se pinta fuera de la
  pantalla de ajustes, sin margen y en una tercera fila de la rejilla; el perfil queda
  encogido en una caja con scroll propio de ~390 px.
- **Cabeceras incoherentes**: cada pantalla usa un tamaño de título, márgenes (14/22 px
  frente a 24/32 px) y anchos máximos distintos; Inicio no tiene título.
- **Estados vacíos**: Informes muestra un área vacía con una frase; Objetivos, Historial y
  Entrenar no explican qué hacer a continuación.
- **Densidad**: Objetivos usa tarjetas de 280 px en una columna con el resto de la pantalla
  vacío; el aviso de entrenamiento en curso rompe la rejilla de la ventana.

## What Changes

- Navegación lateral agrupada (Hoy · Entrenamiento · Progreso · Ajustes) que a menos de
  1100 px se pliega a un carril de iconos con nombre accesible y tooltip; atajos ⌘1…⌘9.
- Componente común de página (`PageHeader` + contenedor) con la misma tipografía,
  márgenes y ancho máximo de lectura en todas las pantallas.
- Ajustes integra "Entrenamiento" como una sección más de su menú lateral.
- Componente común `EmptyState` (qué falta y una acción) en Informes, Objetivos, Historial,
  Entrenar y Recomendaciones.
- Tokens de diseño: escala de espaciado, escala tipográfica, foco visible y superficies;
  limpieza de estilos sueltos. Mismo tema oscuro y acento actuales (sin rebranding).
- Aviso de entrenamiento en curso dentro del área de contenido, sin romper la rejilla.
- Rejilla de Objetivos en columnas que llenan el ancho.
- Vista previa de navegador con backend simulado (`npm run preview:demo`) y script de
  capturas, para revisar la interfaz sin compilar Tauri. No entra en el build de la app.

Sin cambios en datos, migraciones, comandos, permisos, CSP ni textos de salud o ciencia.

## Capabilities

### New Capabilities
- `app-shell`: navegación principal, estructura común de pantalla, estados vacíos y
  comportamiento entre 900 y 1440 px.

### Modified Capabilities
(ninguna: el comportamiento de cada módulo no cambia)

## Impact

- `src/app/` (App, estilos, nuevo `Sidebar`, `PageHeader`, `EmptyState`), cabeceras y
  estados vacíos de `src/features/*`, `SettingsScreen` y `TrainingSettingsPanel`.
- Tests de navegación que buscan los botones del menú por nombre (se mantienen los nombres).
- `preview/` nuevo (solo desarrollo) y script `preview:demo` en `package.json`.

## Suposiciones

- Se mantienen paleta, fuentes del sistema y tema oscuro: "mejorar el diseño" se entiende
  como coherencia, jerarquía y uso del espacio, no como rebranding.
- Iconos SVG propios en línea (sin librería ni recursos remotos).
- Solo macOS: atajos con ⌘ (Ctrl en otros sistemas, sin probar).
- El PR de importación (#15) añade una pantalla: al fusionarse se incorpora al grupo
  Progreso o Ajustes del menú.
