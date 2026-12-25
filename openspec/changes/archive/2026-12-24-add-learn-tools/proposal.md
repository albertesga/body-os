## Why

La primera parte de Aprender cubre el estudio de cada día con los temas incluidos. Falta lo que en Learn OS sirve para
traer material propio, estudiar a medida y ver el avance a largo plazo. Con esto Learn OS deja de hacer falta.

## What Changes

Todo entra en las pantallas que ya existen, sin destinos nuevos en el menú.

- **Apuntar**: un botón en Aprender y un atajo desde cualquier pantalla guardan una idea en segundos. Espera en
  «Por ordenar» hasta convertirse en tarjeta o en fuente.
- **Fuentes**: libros, artículos, vídeos y pódcast con sus citas, marcas de tiempo y transcripción, y las tarjetas
  que salen de cada una.
- **Ver un vídeo aprendiendo**: de YouTube o del ordenador, con notas en su minuto, pausas para recordar, cierre con
  ideas principales y una vuelta días después.
- **Sesión a medida**: tema o tarjeta, minutos y partes elegidas.
- **Todos los métodos**: cada método de práctica con el respaldo que tiene, planes para repetirlo y lo ya hecho.
- **Orden**: temas, colecciones, etiquetas y tipos de tarjeta propios; preguntas propias y usos reales en cada tarjeta.
- **Mapa**: las conexiones entre tarjetas, en dibujo o en lista.
- **Metas, sugerencias, comparación de periodos e informes** en Avance.
- **Tus datos** en Ajustes: importar y exportar tarjetas, copia de seguridad, restaurar y borrar Aprender.

## Capabilities

### New Capabilities
- `learn-capture`: apuntar y ordenar después.
- `learn-sources`: fuentes propias, citas, marcas, transcripciones y propuestas de tarjetas.
- `learn-video`: sesiones de vídeo y su seguimiento.
- `learn-custom-session`: sesión a medida por partes.
- `learn-methods`: métodos de práctica, planes y portafolio.
- `learn-organization`: temas, colecciones, etiquetas y tipos propios.
- `learn-map`: conexiones entre tarjetas.
- `learn-goals`: metas y sugerencias.
- `learn-reports`: comparación, informes e hitos.
- `learn-data`: importar, exportar, copia, restauración y borrado.

### Modified Capabilities
- `learn-library`: preguntas, usos y conexiones en la ficha.
- `learn-progress`: el periodo se puede elegir y comparar.
- `exercise-videos`: el reproductor local admite los vídeos de YouTube que el usuario añade.

## Impact

- **Datos**: ninguna migración. `learn.sqlite3` ya tiene todas las tablas.
- **Ficheros**: solo los que el usuario elige en el diálogo del sistema. La pantalla nunca recibe ni envía rutas.
- **Vídeos del ordenador**: por `bodyos-media:`, solo los de una fuente guardada y con la clave de cada arranque.
- **Red**: solo al pulsar. YouTube, con el mismo interruptor «Vídeos de internet»; los enlaces de una fuente se abren
  en el navegador.
- **Permisos**: comandos nuevos en `main-window`. Ningún plugin nuevo. CSP sin cambios.
- **Dependencias**: `cytoscape` 3 (MIT), que se carga solo al abrir el Mapa.

## Fuera de alcance

- El calendario y el plan diario propios de Learn OS: los sustituyen Semana y Hoy.
- Políticas de consolidación, ventanas de repaso y adaptadores de integración: sin pantalla, el motor usa sus valores.
- Grabar audio, IA y Google Calendar.
