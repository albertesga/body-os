## Decisions

- **Sin migración**: añadirlos en la base como los cuatro de serie obligaría a cambiar `ThemeKey` y la tabla. No hay ninguna regla que dependa de
  ellos, así que basta con ofrecerlos y crearlos al usarlos.
- **Color**: violeta y marrón. Si otro tema ya lo tiene, el primero libre, mejor si no es el del otro; si no queda ninguno, el suyo.
- **Rust y frontend**: todo en el frontend, con `save_theme` y `save_island`. Si la isla falla después de crear el tema, reintentar usa el ya creado.

## Capabilities, permisos y CSP

Ninguno.

## Migraciones

Ninguna.
