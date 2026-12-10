# Proposal

## Why

Prompt 4 de Tito: registrar entrenamientos reales en el gimnasio de forma rápida, con
guardado automático, historial inmutable ligado a la versión de rutina usada, estimación de
1RM con criterio y progresión con recomendaciones que se aceptan o rechazan. Hasta ahora el
calendario solo permite marcar una sesión como completada, sin series.

## What Changes

- Pantalla de entrenamiento en curso: cabecera (nombre, duración prevista, progreso), lista
  de ejercicios expandibles con músculos, series y repeticiones objetivo, RIR objetivo,
  descanso y carga anterior.
- Registro de series (peso, reps, RIR, RPE opcional, duración, descanso, notas, dolor
  opcional) con guardado automático, botón grande de completar serie, temporizador de
  descanso, controles rápidos ±incremento y ±1 rep, último resultado visible.
- Añadir series, eliminar series no completadas, cambiar, saltar, añadir y reordenar
  ejercicios. Finalizar o cancelar conservando lo registrado. Recuperar la sesión al reabrir.
- Unidades kg y lb (preferencia de visualización; se guarda siempre en kg).
- Historial inmutable: cada sesión finalizada o cancelada queda como registro de solo
  lectura con instantánea de la prescripción y la versión de rutina usada. Bloqueado también
  en SQLite con triggers.
- e1RM con Epley solo en series válidas (carga externa, ≤10 repeticiones efectivas, cerca
  del fallo), marcado siempre como estimación; progresión por ejercicio en el tiempo y
  comparación de dos periodos solo dentro del mismo ejercicio.
- Al completar un ejercicio: mejor marca anterior, marca actual, incremento, carga
  recomendada y objetivo para la próxima sesión (doble progresión), aceptables o rechazables.
- Migración `0004_workout_log.sql` aditiva y comandos IPC nuevos.

**Afecta a**: esquema SQLite (migración nueva), comandos y permisos IPC, y **datos de salud**
(dolor o molestias por serie), solo en local. Sin cambios de CSP ni plugins.

## Reparto con la fase 2 (`add-recovery-and-progression`)

Este change absorbe de la fase 2 lo que hace falta para recomendar la próxima carga:
**doble progresión, propuestas explicables sin doble subida, incrementos mínimos por
equipamiento** y aceptar/rechazar. La fase 2 se queda con **check-in de recuperación,
bloques con RIR por semana y descargas voluntarias**. Su proposal se actualiza en este
change para quitar lo absorbido.

## Capabilities

### New Capabilities
- `workout-logging`: sesión en curso, registro de series, autoguardado, recuperación,
  edición de la sesión, finalizar y cancelar, unidades.
- `workout-history`: registros históricos inmutables, consulta y detalle.
- `strength-estimation`: e1RM con criterio de validez, progresión por ejercicio y
  comparación de periodos.
- `progression-rules`: doble progresión, incrementos por equipamiento y recomendaciones
  aceptables o rechazables.

### Modified Capabilities
- `training-calendar`: "Marcar completada sin registro en vivo" pasa a convivir con el
  registro; una entrada con sesión registrada no se reabre ni se borra.

## Fuera de alcance

- Check-in de recuperación, bloques, descargas (fase 2).
- Sincronización, exportación, notificaciones del sistema o sonido del temporizador (pediría
  un plugin y permisos nuevos), modo compacto para móvil.
- Superseries y circuitos; series por lado separadas en unilaterales (se registra la carga
  por mano o lado tal como se introduce).
- Otras fórmulas de 1RM o tests reales de 1RM.

## Suposiciones (sin preguntar)

- Una sola sesión en curso a la vez. Se inicia desde una sesión de fuerza del calendario o
  de una rutina (crea la entrada de hoy al empezar) o como "entrenamiento libre" (sin
  entrada de calendario: solo aparece en el historial).
- La versión de rutina usada es la vigente al empezar; se guarda con una copia de la
  prescripción de cada ejercicio.
- Una serie completada se puede corregir mientras la sesión está en curso; solo las no
  completadas se pueden eliminar. Al finalizar o cancelar, todo queda de solo lectura.
- Cancelar conserva la sesión como "cancelada" en el historial y deja la entrada del
  calendario pendiente.
- RPE y RIR se guardan por separado y no se convierten (CLAUDE.md). Sin RIR, el e1RM se
  calcula con las repeticiones hechas y se avisa de que puede infraestimar.
- Dolor 0–10 opcional por serie; con dolor registrado no se recomienda subir carga y se
  muestra un texto de derivación, sin diagnosticar.
- Libras: 1 lb = 0,45359237 kg (definición exacta). Incrementos por defecto heurísticos
  (barra 2,5 kg, mancuernas 2 kg, máquina y polea 5 kg, kettlebell 4 kg), editables.
- La migración toma el número 0004; la fase 2 usará el siguiente libre.

## Impact

Dominio (`crates/domain`: workout, e1rm, progression), almacenamiento (migración 0004 y
repositorio), `src-tauri` (≈18 comandos nuevos, permisos en `build.rs` y capability `main`),
frontend (`src/features/workout`, historial y progreso, ajustes de unidades). Puertas de
parada: datos, migraciones, permisos y más de 8 tareas.
