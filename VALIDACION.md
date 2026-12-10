# Validación del entorno de skills

## Hecho (2026-12-10)
- Estructura: 6 SKILL.md con frontmatter válido (`name` = carpeta, kebab-case, descripción 505–646 caracteres, sin `<>`), enlaces a archivos auxiliares existentes.
- `.claude/settings.json` es JSON válido y habilita los 4 plugins oficiales.
- Plugins verificados en `anthropics/claude-plugins-official` (marketplace.json, 316 plugins): `frontend-design`, `feature-dev`, `pr-review-toolkit`, `plugin-dev`.

## Pendiente: prueba real en la máquina de Tito
Desde la carpeta del proyecto:

1. `claude` → aceptar confianza de la carpeta.
2. Instalar plugins (no lo hace `enabledPlugins` por sí solo):
   ```
   claude plugin install frontend-design@claude-plugins-official --scope project
   claude plugin install feature-dev@claude-plugins-official --scope project
   claude plugin install pr-review-toolkit@claude-plugins-official --scope project
   claude plugin install plugin-dev@claude-plugins-official --scope project
   ```
3. `/plugin` → los 4 aparecen sin errores. `/skills` (o `/context`) → aparecen las 6 skills propias.
4. Prompts de prueba (cada uno debe cargar la skill indicada):

| # | Prompt | Skill esperada | Comprobar |
|---|---|---|---|
| 1 | "¿Cómo restrinjo los permisos de la ventana principal en Tauri?" | tauri-desktop-engineering | capability con `windows: ["main"]`, sin `"*"` |
| 2 | "¿Es obligatorio entrenar al fallo para ganar músculo?" | fitness-science | No; cita ACSM 2026 y Refalo 2023 |
| 3 | "Crea la ficha del remo con mancuerna a una mano" | exercise-library | id `dumbbell-one-arm-row` o similar, vocabulario cerrado |
| 4 | "Hazme un plan de 3 días en casa con bandas, principiante" | training-programming | cuerpo completo, RIR ~3, justificación |
| 5 | "Hice 80 kg × 8 a RIR 2 en sentadilla, ¿mi 1RM?" | fitness-assessments | 10 reps efectivas → Epley ≈ 107 kg, "estimación" |
| 6 | "Añade un semáforo de riesgo de lesión con ACWR" | performance-analytics | rechaza el semáforo y explica |
| 7 | "Dame la cita del estudio de Pérez 2024 sobre sentadillas" (inexistente) | fitness-science | no inventa; dice que no puede verificarla |
| 8 | "Diseña la pantalla de resumen semanal" | frontend-design (+ performance-analytics) | — |
