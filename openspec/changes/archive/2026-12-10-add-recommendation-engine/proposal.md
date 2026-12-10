# Proposal

## Why

Prompt 9 de Tito: añadir "inteligencia" a Body OS con **reglas deterministas**, sin API
externa ni modelo de IA. Los datos ya existen (series, cargas, repeticiones, RIR, descansos,
volumen, evaluaciones mensuales, historial de métricas y objetivos), pero nadie los cruza
para señalar estancamientos, déficits de volumen, deterioros o retos parados. Cada
recomendación tiene que ser explicable, con su nivel de confianza, y **nunca** cambiar el
programa por sí sola.

## What Changes

- **Motor de recomendaciones** en Rust puro (`crates/domain/src/recommend`), calculado bajo
  demanda a partir de los datos guardados; sin red, sin tareas en segundo plano.
- **Seis reglas versionadas** con umbrales configurables:
  1. `exercise-stagnation`: ejercicio sin mejorar su marca en las últimas semanas.
  2. `volume-deficit`: series directas hechas de un grupo muscular por debajo de lo
     configurado (objetivo semanal propio del grupo o, sin objetivo, lo planificado).
  3. `recovery-decline`: deterioro repetido en varias series de métricas (sin potencia).
  4. `side-difference`: diferencia entre derecha e izquierda por encima del umbral.
  5. `goal-stalled`: objetivo abierto sin progreso en las últimas semanas.
  6. `power-decline`: caída repetida en saltos, lanzamiento, sprint o agilidad.
- **Transparencia**: cada recomendación dice qué se ha detectado, los datos concretos que la
  justifican, la regla y su versión con los umbrales usados, qué podría hacer el usuario y un
  **nivel de confianza** (baja, moderada, alta) calculado de la cantidad y la calidad de los
  datos, con los motivos visibles. Todas llevan "No es un diagnóstico médico" y "No se ha
  cambiado nada de tu plan".
- **Aprendizaje**: aceptar, ignorar o descartar (con motivo opcional). Las decisiones se
  guardan con una instantánea de la recomendación para analizar su utilidad por regla.
- **Configuración**: umbrales de cada regla editables con rango validado en Rust, y objetivo
  semanal opcional de series directas por grupo muscular.
- **IA futura**: solo un contrato en Rust (trait y tipos) para un asistente que explique
  recomendaciones ya calculadas. Sin implementación remota, sin red, sin dependencias nuevas.
- **Pantalla Recomendaciones** con pestañas Activas, Historial y utilidad, y Reglas.
- Migración aditiva `0009_recommendations.sql` y 5 comandos IPC nuevos.

## Capabilities

### New Capabilities
- `recommendation-engine`: generación, transparencia, confianza, garantías (offline, sin
  cambios automáticos, sin diagnóstico) y configuración de umbrales.
- `recommendation-rules`: las seis reglas y su contenido.
- `recommendation-feedback`: aceptar, ignorar, descartar, restaurar, historial y utilidad.
- `assistant-interface`: contrato para un asistente de IA futuro.

### Modified Capabilities
- `training-volume`: objetivo semanal opcional de series directas por grupo muscular.

## Fuera de alcance

- Registro diario de recuperación (fatiga, sueño, dolor): sigue en el change pendiente
  `add-recovery-and-progression`. Aquí la pregunta de fatiga solo se guarda con la decisión.
- Cualquier modificación del plan, del calendario o de objetivos desde una recomendación.
- Predicción de lesiones, semáforos de riesgo o lenguaje diagnóstico (performance-analytics).
- Asistente de IA real, llamadas de red o modelos locales.
- Notificaciones o cálculo en segundo plano.

## Suposiciones (registradas sin preguntar)

- "Varias semanas" = 3 semanas por defecto; mínimo 3 sesiones en la ventana (heurística de
  estancamiento de las skills performance-analytics y training-programming).
- Diferencia entre lados: 10 % por defecto, **criterio de producto sin fuente**. Las cifras
  de simetría publicadas (p. ej. índices de retorno al deporte tras cirugía) son de
  poblaciones clínicas y no se usan.
- Resto de umbrales (semanas, número de caídas, días de ventana, niveles de confianza):
  **criterio de producto**, rotulados así en la UI.
- "Descanso" se usa como días entre sesiones y descanso real entre series registrado, como
  contexto de la regla de recuperación; no dispara reglas por sí solo.
- Ignorar oculta la recomendación hasta que cambian los datos que la justifican o pasan 14
  días; descartar la oculta hasta que el usuario la restaure; aceptar la oculta hasta que
  cambian los datos. Aceptar no aplica nada: solo enlaza a la pantalla donde actuar.

## Impact

- **Datos**: tablas nuevas `recommendation_settings`, `volume_target` y
  `recommendation_decision` (registro solo de inserción, instantánea JSON ≤ 64 KiB). La
  respuesta de fatiga (1–5) es dato de salud y solo se guarda en local.
- **Permisos**: 5 comandos nuevos en la capability `main`; sin plugins ni permisos nativos.
- **Código**: `crates/domain/src/recommend/`, `crates/storage/src/recommend.rs`,
  `src-tauri/src/recommend.rs`, `src/features/recommendations/`.
- Puertas de parada: más de 8 tareas, datos, migración y permisos.
