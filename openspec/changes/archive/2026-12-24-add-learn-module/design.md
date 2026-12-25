## Context

Learn OS tiene 58.500 líneas de Rust, unos 200 comandos y 24 pantallas en Tailwind. Su dominio y sus
repositorios no dependen de Tauri. En una copia de prueba, compilados aparte con las versiones de este repo,
pasan sus 750 pruebas sin cambiar una línea. Medido en Linux con compilación optimizada: abrir una base nueva,
35 ms; añadir los 205 temas, 3,1 s; copiar esa base con `VACUUM INTO`, 60 ms.

## Goals / Non-Goals

**Goals:** el recorrido diario de estudio completo dentro de Plan OS y con su diseño; conservar los datos y el
historial del usuario; que la segunda parte llegue sin rehacer nada.

**Non-Goals:** fusionar bases de datos, cambiar el motor de repaso, reescribir contenidos, IA.

## Decisions

1. **El motor viaja entero, las pantallas no.** Igual que Comida: `crates/learn` recibe dominio, repositorios,
   migraciones, contenido y pruebas. Las pantallas se escriben con los componentes y tokens de esta app, sin
   Tailwind, shadcn, TanStack Query ni zod.
2. **Base de datos aparte** (`learn.sqlite3`). Learn OS protege su historial con disparadores que impiden borrar o
   reescribir; mezclarla obligaría a renombrar tablas (`calendar_entry` existe en Cuerpo) y a rehacerlos.
3. **Contrato del motor con `ts-rs`, tal cual.** Los tipos que cruzan a la pantalla se exportan desde el crate a
   `src/ipc/bindings/learn/` en `camelCase`, como en Learn OS. Rehacerlos en `snake_case` (lo que se hizo con
   Comida) sería duplicar unos 200 tipos sin ganar nada. Los tipos que juntan módulos (Hoy, Semana) siguen en
   `snake_case`.
4. **Comandos con prefijo `learn_`**, porque Cuerpo ya tiene `get_calendar`, `list_goals` o `get_recommendations`.
   Validación en el motor; errores traducidos al `AppError` de aquí.
5. **El estudio no se copia a la semana.** `get_week` junta las islas con las sesiones de estudio de la otra base
   al leer, como hace con las comidas. Mover una sesión cambia su día y su hora en Aprender, con su historial.
6. **Una sola Semana.** Las entradas de Learn OS con hora se ven en la cuadrícula; las que no la tienen esperan en
   «Por colocar», junto a los entrenos. El calendario de Learn OS no se trae como pantalla.
7. **Repartir el estudio** usa el algoritmo que ya coloca los entrenos: días de estudio y minutos del perfil,
   dominios por prioridad y turnos, y huecos libres de islas, comidas y sesiones. Se enseña antes de guardar.
8. **Hoy.** El estudio con hora compite por hora, como una comida. Sin hora, va al final del día y solo es lo
   principal cuando no queda nada más. Un entreno en curso sigue mandando.
9. **Sesión a pantalla completa**, como el entreno guiado: una pregunta por pantalla y todo con teclado. Cada
   respuesta se guarda al darla. Es una capa sobre la app; al salir se vuelve a donde se estaba.
10. **Identidad por dominio** con la paleta que ya existe: Inglés azul, Historia marrón, Retórica rojo y Humor
    amarillo; los dominios propios, violeta. En grande, la palabra o el nombre de la tarjeta hace de imagen: no se
    traen las escenas ilustradas de Learn OS.
11. **Documentales.** YouTube no se reproduce dentro de `tauri://localhost` (error 153), así que se usa la página
    local de los tutoriales (`tutorials.rs`), que solo conoce identificadores de vídeos incluidos en la app. La
    pantalla manda la clave del documental, nunca una dirección. Sin «Vídeos de internet», se ve la lista y
    ningún vídeo se carga ni se abre. La ficha de FilmAffinity es un enlace que abre el navegador solo al pulsarlo.
12. **Voz.** `speechSynthesis` con voces inglesas instaladas (`localService`); sin ellas, los formatos de audio se
    ocultan y se explica cómo añadirlas. No sale texto del equipo.
13. **Copiar los datos de Learn OS** con las mismas defensas que Comida: solo lectura, `VACUUM INTO` a un temporal,
    `integrity_check`, versión conocida, mismas tablas y disparadores, límites de tamaño y tiempo y renombrado
    final. La parte común sale de `crates/food` a un crate `crates/adopt`.
14. **Fallos separados.** Si `learn.sqlite3` no se abre, solo Aprender lo avisa.

**En Rust:** motor, copia, comandos, reparto y corrección de respuestas.
**En el frontend:** pantallas, filtros de listas ya cargadas, voz, cronómetros y deshacer.

**Comandos nuevos (36), todos con prefijo `learn_`:**
- Alta y perfil: `get_state` (con las respuestas guardadas), `adopt_data`, `complete_setup`, `save_profile`,
  `create_domain`, `get_review_settings`, `save_review_settings`.
- Camino: `get_path`, `get_topic`, `add_topic`, `add_all_topics`.
- Sesión: `get_today`, `start_session`, `finish_session`, `check_answer`, `record_review`,
  `correct_review`, `record_practice`.
- Practicar: `list_formats`, `compose_round`, `get_review_queue`, `postpone_reviews`.
- Biblioteca: `search_cards`, `get_card`, `list_card_types`, `save_card`, `restore_card_version`,
  `set_card_archived`, `set_card_favorite`.
- Documentales: `list_documentaries`, `get_documentary_player`, `open_documentary_page`.
- Avance: `get_progress`.
- Semana: `propose_week`, `save_block`, `set_block_status`.

`get_week` devuelve además `study`. Aceptar el reparto usa `save_block` por cada sesión, con deshacer.

**Capabilities:** esos 36 permisos en `main-window`. **CSP y permisos de plugins:** ninguno.

**Migraciones:** ninguna en `body-os.sqlite3` ni `food.sqlite3`. `learn.sqlite3` nace con las 31 de Learn OS.
Para volver atrás basta con borrar ese fichero.

## Risks / Trade-offs

- El menú pasa a 14 destinos → caben a 900 px de alto; con menos, la barra se desplaza como hasta ahora.
- `camelCase` y `snake_case` conviven en los tipos → cada módulo usa uno y la carpeta lo separa.
- Leer la carpeta de otra app en macOS → sin probar en un Mac; la app lo dice si el sistema lo impide.
- Una versión de Learn OS más nueva que el motor copiado → la copia se rechaza con un mensaje claro.
- Notas y votos de documentales con fecha de consulta (2026-12-24) → se muestra la fecha; no se actualizan solos.
