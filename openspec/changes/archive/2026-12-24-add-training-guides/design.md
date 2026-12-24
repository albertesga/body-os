## Context

Existen la biblioteca (237 ejercicios con dibujo y tutorial), las reglas de dosis (`item_prescription`), las
rutinas propias y la semana tipo. Falta decir qué hacer según lo que se quiere mejorar.

## Goals / Non-Goals

- Dos toques desde Plan hasta tener una rutina de pádel guardada.
- No crear otro motor de reglas ni otro plan paralelo: una guía acaba en "Mis rutinas".
- No prometer resultados ni prevención de lesiones.

## Decisions

1. **Contenido en un JSON versionado** (`data/guides/guides.json`), validado en Rust: ids de ejercicio,
   fuentes y textos existen. Cada hueco lista ejercicios por orden de preferencia.
2. **Rust elige**: el primero visible, dentro del nivel y con el material del perfil, sin repetir. Si ninguno
   encaja, el hueco se queda fuera y la guía dice qué falta.
3. **Dosis de `item_prescription`** con el objetivo de la guía, pasado por `effective_goal` (menores de 18 sin
   cargas altas). El JSON solo puede bajar las series y el descanso: calentar es una serie seguida; los saltos, dos series.
4. **`add_guide_routine(guide_id, routine_id)`** resuelve y guarda en Rust: la interfaz no manda dosis y la
   rutina conserva el objetivo con que se calculó.
5. **"Ya la tienes"** = hay una rutina activa con ese nombre. Si el usuario la renombra, puede añadirla otra vez.
6. **Lugar**: en Plan, entre la semana y Mis rutinas, para que no queden al final. Sin destino nuevo en la barra lateral.
7. **Fuentes**: junto a cada idea va una etiqueta corta; la cita completa y sus límites, plegados.

## Risks / Trade-offs

- En pádel solo hay un ensayo pequeño (Sáez de Villarreal 2023): la guía lo dice y usa tenis y guías generales
  como aproximación.
- El catálogo no tiene ejercicios de equilibrio (apoyo a una pierna, marcha en tándem): la guía de longevidad lo
  recomienda en texto y su rutina se llama "piernas y movilidad". Pendiente añadirlos.
- El paseo del granjero se registra en repeticiones: no sale en las guías hasta que se mida en segundos.
- Una rutina de movilidad en la semana cuenta como sesión en el calendario: ya pasaba con las propias.
