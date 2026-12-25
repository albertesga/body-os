## Why

Comida y Aprender tienen copia, restauración y copia previa. Cuerpo y la Semana no tienen ninguna: si se estropea el
ordenador o el fichero, se pierden los entrenos, las marcas, los objetivos y las islas. Además, una versión nueva de la app
cambia la base al abrirla y la anterior ya no la abre: hoy hay que copiar la carpeta a mano antes de actualizar.

## What Changes

- **Ajustes → Copias**: un solo sitio para guardar **todo** Plan OS en un fichero (Cuerpo, Semana, Comida, Aprender y las
  fotos y vídeos de los intentos) y para volver a él.
- **Restaurar** enseña de cuándo es la copia y qué trae, pide escribir RESTAURAR y guarda antes otra copia de lo que hay.
- **Al actualizar**: antes de cambiar una base a la versión nueva, la app guarda sola una copia. Se quedan las 3 últimas.
- **Si la app no puede abrir los datos de Cuerpo**, la pantalla de error ofrece restaurar una copia, en vez de dejarte fuera.

Las copias sueltas de Comida y de Aprender siguen donde están y sirven igual.

## Capabilities

### New Capabilities
- `full-copy`: copia completa de Plan OS, restauración y copia automática al actualizar.

### Modified Capabilities

Ninguna.

## Impact

- **Datos**: ninguna tabla ni migración nueva. Restaurar cambia los datos de las tres bases, siempre con copia previa.
- **Ficheros**: el que el usuario elige en el diálogo del sistema, y `backups/` en la carpeta de datos de la app. La pantalla
  nunca recibe ni envía rutas.
- **Permisos**: 5 comandos propios nuevos en `main-window`. Ningún plugin nuevo. CSP sin cambios. Sin red.
- **Dependencias**: ninguna nueva; `zip` y `sha2` ya están en el proyecto y pasan a usarse también desde `src-tauri`.

## Suposiciones

- El fichero no va cifrado, y la pantalla lo dice: lleva datos de salud y conviene guardarlo en un sitio propio.
- Los vídeos del ordenador que usa Aprender no van dentro, como en su copia de ahora.
- Se restaura todo lo que trae la copia. Para volver solo a Comida o a Aprender está la copia de cada uno.
- Fuera: copias programadas cada semana y copias en la nube.
