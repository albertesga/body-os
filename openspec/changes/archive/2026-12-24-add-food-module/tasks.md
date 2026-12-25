## 1. Motor

- [x] 1.1 `crates/food` con dominio, repositorios, importadores, migraciones y datos de `food-os@2aeb696`, y sus pruebas en verde con las versiones de este repo
- [x] 1.2 Fotos, vídeos y atribuciones, con prueba de que todo fichero tiene autor y licencia
- [x] 1.3 Estado de Comida en `AppState`: abrir `food.sqlite3`, importar alimentos en segundo plano y seguir funcionando si falla, con tests
- [x] 1.4 Copia de los datos de Food OS, con tests de original intacto, base dañada, versión más nueva y copia interrumpida

## 2. Comandos

- [x] 2.1 Alta, objetivo y perfil compartido (`get_food_state`, `adopt_food_data`, `preview_food_target`, `complete_food_setup`, `save_food_target`), con tests de menor de edad y de objetivo que no cambia solo
- [x] 2.2 Recetas y restricciones (`list_recipes`, `get_recipe`, `set_recipe_preference`, `list_ingredient_reviews`, `confirm_ingredient_reviews`), con tests
- [x] 2.3 Comidas (`get_food_day`, `fill_meal_week`, `list_meal_options`, `plan_recipe`, `move_meal`, `update_meal`, `remove_meal`, `log_meal`, `undo_meal_log`), con tests
- [x] 2.4 Compra y nutrición (`get_shopping_list`, `set_shopping_item`, `add_shopping_item`, `get_shopping_text`, `get_nutrition_week`), con tests
- [x] 2.5 Comidas en `get_week`, en el tiempo por tema y como hueco ocupado en la propuesta, con tests
- [x] 2.6 Vídeos de recetas por `bodyos-media:`, con tests de ruta desconocida y de rango

## 3. Interfaz

- [x] 3.1 Menú con Hoy y Semana comunes, grupos Cuerpo y Comida y atajos del 1 al 9, con tests
- [x] 3.2 Alta de Comida y copia de los datos de Food OS, con tests
- [x] 3.3 Recetas: galería, filtros, ficha, preferencias y revisión de ingredientes, con tests
- [x] 3.4 Cocinar paso a paso con temporizador y registro, con tests
- [x] 3.5 Comidas en Semana: ver, mover, cambiar, rellenar y deshacer, con tests
- [x] 3.6 Hoy común: lo siguiente y el día en orden, con tests
- [x] 3.7 Compra y Nutrición, con tests
- [x] 3.8 Créditos, datos de ejemplo en `preview/` y capturas a 900 y 1440 px

## 4. Verificación

- [x] 4.1 CLAUDE.md y CI al día con `crates/food`
- [x] 4.2 `openspec validate --strict`, checks de Rust y frontend, `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer`
