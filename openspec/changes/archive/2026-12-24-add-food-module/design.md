## Context

Food OS tiene 47.000 líneas de Rust, 170 comandos y pantallas propias en Tailwind. Su dominio, su base de
datos y sus importadores no dependen de Tauri. En una copia de prueba, compilados con las dependencias de
este repo (salvo `zip`, que allí es la 2 y habrá que adaptar a la 9), pasan 407 de 408 pruebas; la que falla
solo busca los vídeos, que no se copiaron. Quedaron fuera de esa copia cuatro ficheros de su capa de
comandos. El primer arranque importa los alimentos en 6,5 s (compilación optimizada, en Linux) y copiar una
base ya llena con `VACUUM INTO`, menos de un segundo, sin cambiar el original.

## Goals / Non-Goals

**Goals:** el recorrido completo de comida (semana, compra, cocinar, registrar) dentro de Plan OS y con
su diseño; conservar los datos del usuario; que lo que falta pueda llegar después sin rehacer nada.

**Non-Goals:** fusionar las dos bases de datos, traer las herramientas avanzadas, reescribir el motor, red.

## Decisions

1. **El motor viaja entero, las pantallas no.** `crates/food` recibe dominio, repositorios, importadores,
   migraciones y pruebas de Food OS. Llevarlo a medias rompería sus migraciones y sus pruebas. Las
   pantallas se escriben de nuevo con los componentes y tokens de esta app: ni Tailwind, ni shadcn, ni
   Recharts, ni Zustand.
2. **Base de datos aparte** (`food.sqlite3`). Conserva sus migraciones, sus registros inmutables y la
   posibilidad de copiar la del usuario tal cual. Alternativa descartada: una sola base; obligaría a
   renombrar tablas (`user_profile` existe en las dos) y a convertir los históricos.
3. **Las comidas no son islas guardadas.** `get_week` junta las islas de su base con las comidas de la
   otra al leer. No hay copia que se pueda desincronizar ni enlace entre ficheros.
4. **Mover una comida** en la semana cambia su día y su hora en `plan_entry`, conservando su franja
   (desayuno, comida…). Una comida registrada no se mueve.
5. **Comandos por caso de uso**, no los 170 de Food OS. Tipos nuevos en `snake_case` con `ts-rs`; el
   contrato interno del motor no llega a la WebView. Errores del motor traducidos al `AppError` de aquí.
6. **Un solo perfil.** Manda el de Cuerpo. La edad, el sexo, la altura y el peso se copian a Comida
   al calcular un objetivo, al abrir Nutrición y al traer los datos. El objetivo diario no cambia solo:
   Nutrición avisa y ofrece recalcularlo.
7. **Copiar los datos de Food OS**: abrir el original en solo lectura, `VACUUM INTO` a un temporal,
   `integrity_check`, comprobar que su versión no es más nueva que la conocida, migrar el temporal,
   comprobar que tiene las tablas y los disparadores de Food OS y ninguno más, y renombrarlo. Con límite de
   tamaño y de tiempo, sin seguir enlaces y sin bloquear las demás pantallas. Si algo falla, no queda nada a medias. Solo se ofrece mientras Comida esté sin configurar.
8. **Alimentos en segundo plano.** El primer uso importa los datos USDA (CC0) en otro hilo, como en Food OS.
   Mientras tanto Comida dice que se está preparando; el resto de la app funciona.
9. **Fotos y vídeos.** Fotos en `public/recipe-photos` (`img-src 'self'`). Vídeos por `bodyos-media:`, que ya
   sirve los clips de ejercicios con rangos y límite de concurrencia. La CSP no cambia.
10. **Hoy.** Si hay entreno en curso, manda. Si no, la primera cosa pendiente del día por hora. Una sesión
    sin hora sigue mandando como ahora. Si Comida no está configurada, Hoy queda exactamente como está.
11. **Menores de 18 años.** Food OS no calcula objetivos para menores. Con un perfil de 16 o 17 años, el
    grupo Comida explica por qué no está disponible y no guarda nada.

**En Rust:** motor, copia, comandos, propuesta, lista de la compra y totales.
**En el frontend:** pantallas, filtros de la lista ya cargada, temporizador de cocina y deshacer.

**Comandos nuevos (24):** `get_food_state`, `adopt_food_data`, `preview_food_target`, `complete_food_setup`,
`save_food_target`, `list_recipes`, `get_recipe`, `set_recipe_preference`, `list_ingredient_reviews`,
`confirm_ingredient_reviews`, `get_food_day`, `fill_meal_week`, `list_meal_options`, `plan_recipe`,
`move_meal`, `update_meal`, `remove_meal`, `log_meal`, `undo_meal_log`, `get_shopping_list`,
`set_shopping_item`, `add_shopping_item`, `get_shopping_text`, `get_nutrition_week`.
`get_week` devuelve además `meals`.

**Capabilities:** esos 24 permisos en `main-window`. **CSP y permisos de plugins:** ninguno.

**Migraciones:** ninguna en `body-os.sqlite3`. `food.sqlite3` nace con las 12 de Food OS sin cambios.
Para volver atrás basta con borrar ese fichero.

## Risks / Trade-offs

- El repo público crece 54 MB → son los mismos ficheros con licencia libre que ya publica `food-os`.
- El motor tiene comentarios y nombres de prueba en español y tipos en `camelCase` → se acepta dentro del
  crate; la frontera con la app cumple las reglas de aquí.
- Leer la carpeta de otra app en macOS → no está probado en un Mac; si el sistema lo impide, se puede
  elegir el fichero con el diálogo que ya usa Importar.
- Dos bases y una sola pantalla: si falla Comida, Semana y Hoy siguen mostrando lo demás y lo dicen.
- Una versión de Food OS más nueva que el motor copiado → la copia se rechaza con un mensaje claro.
- 28 comidas a la semana llenan la cuadrícula → una línea por comida; el detalle, en su ficha.
