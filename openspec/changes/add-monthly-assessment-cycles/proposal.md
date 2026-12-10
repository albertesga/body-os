# Proposal

## Why

Fase 2 del prompt 5 (Monthly Assessment). Con la biblioteca, los resultados y la comparación
de `add-assessment-library-and-results`, falta organizar la medición en ciclos: cada mes un
ciclo nuevo, pruebas repartidas en los primeros siete días para no hacer todas las máximas
en una sesión, y un calendario de assessment separado del de entrenamiento.

## What Changes

- Plan de evaluación: el usuario elige qué métricas medir y con qué frecuencia (mensual o
  trimestral, con mes de inicio).
- Ciclo mensual generado el día 1 (o al abrir la app por primera vez en el mes) con las
  métricas que tocan ese mes.
- Reparto automático en los días 1–7 por intensidad: no fatigantes al principio y en
  condiciones repetibles, potencia y velocidad antes que fuerza, como mucho una prueba
  máxima de cardio por día. Reglas marcadas como "heurística de la app".
- Calendario de assessment propio (semana y mes), sin mezclarse con el de entrenamiento.
- Marcar hecha (enlaza con un resultado), omitir con motivo, reprogramar, añadir pruebas
  sueltas al ciclo y registrar resultados manualmente desde el ciclo.
- Comparación entre ciclos (reutiliza la comparación de meses de la fase 1).
- Migración aditiva (siguiente número libre) y comandos IPC nuevos.

**Afecta a**: esquema SQLite, comandos y permisos IPC. Sin datos de salud nuevos más allá de
los de la fase 1.

## Capabilities

### New Capabilities
- `assessment-planning`: selección, frecuencia, generación del ciclo, reparto, estados.
- `assessment-calendar`: calendario de assessment separado.

### Modified Capabilities
- `assessment-results` (fase 1): un resultado puede enlazarse a una prueba del ciclo.

## Fuera de alcance

- Notificaciones del sistema (pediría plugin y permisos).
- Ajustar el reparto según el calendario de entrenamiento: el módulo es independiente; solo
  se muestra un aviso informativo si ese día hay una sesión de fuerza o cardio intensa.
- Frecuencias distintas de mensual y trimestral.

## Suposiciones (sin preguntar)

- Mes natural en la zona local. Si la app no se abre el día 1, el ciclo se genera al abrirla
  y reparte desde ese día; si ya pasó el día 7, reparte en los 7 días siguientes y lo avisa.
- Máximo por día, por defecto: 1 prueba de cardio máxima, 3 pruebas máximas en total.
  Heurística de producto, editable, sin referencia verificada.
- Una prueba omitida no se recupera sola en el ciclo siguiente.
- Reprogramar fuera de los días 1–7 está permitido dentro del mismo mes.
