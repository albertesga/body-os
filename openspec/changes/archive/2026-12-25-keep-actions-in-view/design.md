## Contexto

`tauri.conf.json` abre la ventana con 1440 × 900 px de contenido, más la barra de título. Un MacBook Pro de 14 pulgadas tiene 1512 × 982
puntos menos la barra de menús y el Dock. `NSWindow.center()` coloca la ventana, pero no la encoge.

## Decisiones

1. **`preventOverflow` con margen**, sin `center`. En `tauri-runtime-wry` 2.13 recorta el tamaño a la zona de trabajo del monitor. En
   macOS no cuenta la barra de título, así que se le resta un margen de 80 px físicos (40 puntos en una pantalla Retina).
   Con `center`, Tauri calcula la posición sin la barra de título y la ventana bajaría unos puntos de más; sin ella la centra macOS.
2. **Un solo estilo para el pie de los formularios**: `.settings-actions`, `.form-actions` y `.wk-actions` de un formulario pasan a ser
   `position: sticky` pegados al borde, con el fondo de su panel. Los formularios que no tenían pie lo ganan. No hay componentes nuevos ni cálculos de altura.
3. **Traer los datos desde Hoy** usa los dos comandos que ya existen, uno detrás de otro. Si uno falla, el otro sigue y se dice cuál no
   ha podido ser. Cada uno conserva su garantía: o entra todo o no cambia nada.
4. **Apartados de Ajustes**: los cuatro bloques siguen montados y solo se ve uno (`hidden`), para que cambiar de apartado no pierda lo escrito.
5. **Ventanas bajas**: por debajo de 860 px de alto se reducen los títulos y el bloque principal de Hoy con una media query de altura.

## Riesgos

- Un pie pegado tapa parte del formulario en ventanas muy bajas → mide una fila y solo se usa en formularios más altos que él.
- `preventOverflow` no se puede probar aquí en macOS → se comprueba en Linux con una pantalla virtual pequeña y, en el Mac, al instalar.
