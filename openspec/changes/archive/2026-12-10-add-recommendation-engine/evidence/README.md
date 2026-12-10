# Evidencias de las recomendaciones

**Todos los datos son simulados** (`src/test/recommendations.ts`, los mismos que usan los
tests del frontend). No son de una persona ni de un estudio.

Pantalla (Chromium y Playwright, backend simulado con `mockIPC`), a 1440 px y 900 px
(imágenes reducidas a 128 colores):
- `rec-top-*`: cabecera, pestañas y primera tarjeta.
- `rec-stagnation|volume|recovery|sides|goal|power-1440`: una tarjeta por regla (qué se ha
  detectado, datos, regla con umbrales y origen, opciones, confianza y avisos fijos).
- `rec-recovery-900`: recuperación con la pregunta opcional de fatiga.
- `rec-feedback-1440`: utilidad por regla ("pocas decisiones") e historial con restaurar.
- `rec-rules-*`: umbrales con valor por defecto, rango y origen; objetivos semanales por grupo.
- `rec-empty-*`: estado vacío y "faltan datos" por regla.

Falta la prueba nativa (`npm run tauri dev` en macOS).
