## Why

El usuario quiere en Plan OS todo lo que hoy hace Learn OS. La semana ya reserva tiempo para aprender, pero no
sabe qué toca estudiar ni qué se ha repasado, y obliga a abrir otra app.

## What Changes

Learn OS entra en dos partes. Esta es la primera y deja completo el uso de cada día; la segunda,
`add-learn-tools`, trae el resto y va justo después.

**En este change**
- **Grupo Aprender en el menú**: Camino, Practicar, Biblioteca y Avance.
- **Camino**: los 205 temas de Inglés, Historia, Retórica y Humor en orden (1.573 tarjetas), con sus
  documentales. Los dominios propios que ya existan se conservan.
- **Sesión guiada** de 5, 12 o 20 minutos con un botón: Conoce, Reconoce, Recuerda y Usa.
- **Practicar**: los 16 formatos de ejercicio y los repasos del día.
- **Biblioteca**: buscar, ver, crear, editar, marcar y archivar tarjetas, y 262 documentales y películas.
- **Avance**: lo recordado, lo visto y lo usado por dominio, sin nota global.
- **Estudio en la Semana y en Hoy**: las sesiones de estudio se ven a su hora, se mueven y se empiezan desde
  ahí. Un botón las reparte en los huecos de la semana.
- **Traer los datos de Learn OS**: una copia de su base de datos, sin tocar la original.
- **Motor de Learn OS** entero como crate `crates/learn`, sin Tauri, con sus 750 pruebas.

**En `add-learn-tools`**
- Captura rápida y bandeja «Por ordenar».
- Fuentes, transcripciones y sesiones de vídeo, también con vídeos del ordenador.
- Sesión a medida, práctica por metodología y portafolio.
- Mapa de conexiones, temas, colecciones, etiquetas y tipos de tarjeta propios.
- Objetivos de estudio, recomendaciones, comparación de periodos e informes.
- Importar y exportar tarjetas, copia de seguridad, restauración y borrado de Aprender.

## Capabilities

### New Capabilities
- `learn-setup`: alta de Aprender, perfil de estudio y copia de los datos de Learn OS.
- `learn-path`: camino de temas por dominio.
- `learn-session`: sesión guiada y corrección de las respuestas.
- `learn-practice`: ejercicios sueltos y repasos.
- `learn-library`: tarjetas y su historia.
- `learn-documentaries`: documentales y películas para cada tema.
- `learn-progress`: indicadores por dominio.
- `learn-week`: sesiones de estudio en la semana.

### Modified Capabilities
- `app-shell`: grupo Aprender en el menú.
- `today-screen`: el estudio entra en lo siguiente que toca y en el día.
- `week-planner`: el estudio ocupa sitio y cuenta en el tiempo de Aprender.
- `exercise-videos`: el reproductor local admite también los vídeos del catálogo de documentales.

## Impact

- **Datos**: base nueva `learn.sqlite3` junto a las otras dos, con las 31 migraciones de Learn OS sin cambios.
  Las bases de Cuerpo y Comida no cambian. Con todos los temas añadidos ocupa 21 MB (medido).
- **Lectura fuera de la carpeta de la app**: solo
  `~/Library/Application Support/com.learnos.app/learn-os.db`, en modo lectura y si el usuario lo pide.
- **Permisos**: 36 comandos nuevos en `main-window`. Ningún plugin nuevo.
- **Seguridad**: CSP y `tauri.conf.json` sin cambios. La red se usa solo al ver un documental, con el mismo
  interruptor «Vídeos de internet» y el mismo reproductor local que los tutoriales.
- **Dependencias**: `fsrs` 7.0.0 (repetición espaciada, BSD-3-Clause), `rusqlite_migration` y `sha2`.
- **Tamaño**: 2 MB de contenido compilado en la app.
- **Base de la rama**: PR #32. Origen del código: `learn-os` en `abf2f0d` (su `main`).

### Lo sensible de la segunda parte, para aprobarlo junto

- Leer y escribir ficheros que el usuario elige en el diálogo del sistema (importar, exportar, copias,
  transcripciones). La pantalla nunca recibe ni envía rutas.
- Ver vídeos del ordenador por `bodyos-media:`, solo los que el usuario haya elegido.
- Reproducir los vídeos de YouTube que el usuario añada, además de los del catálogo.
- Borrar los datos de Aprender, con una frase de confirmación escrita.
- Una librería de pantalla para el mapa de conexiones (`cytoscape`, la que usa Learn OS), que se carga solo al
  abrirlo.

Su spec se escribe antes de implementarla. Si pidiera algo sensible que no esté en esta lista, se vuelve a
preguntar.

## Fuera de alcance

- Google Calendar, sincronización entre equipos y grabar audio.
- Lo que Learn OS todavía no hace (por ejemplo, iniciar «Walk & Talk»).

## Suposiciones

- Desde este change, lo nuevo de Aprender se desarrolla aquí. `learn-os` queda como está.
- El calendario propio de Learn OS desaparece como pantalla: todo se ve en la única Semana, con sus datos.
- «Avance» es el nombre del progreso de Aprender, para no tener dos «Progreso» en el menú.
