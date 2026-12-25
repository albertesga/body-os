## Why

La Semana ya reúne entrenos, comidas, estudio e islas, pero no sabe qué hay en Google Calendar: propone horas encima de
reuniones y lo planificado no se ve en el móvil. El usuario quiere las dos cosas en sincronía.

## What Changes

- **Vía: el Calendario de macOS (EventKit)**, con la cuenta de Google añadida en el Mac. La app no se conecta a internet
  ni guarda contraseñas: habla con el calendario del Mac, y macOS sincroniza con Google.
- **De Google a Plan OS**: los eventos de los calendarios elegidos se ven en la Semana, en gris y sin poder tocarlos, y
  cuentan como tiempo ocupado al proponer horas.
- **De Plan OS a Google**: islas, entrenos y estudio con hora se escriben en **un calendario aparte**, "Plan OS". Las
  comidas también, si se activan. La app nunca escribe en ningún otro calendario.
- **Vuelta**: mover o alargar en Google un evento de "Plan OS" mueve su isla, entreno, estudio o comida. Borrarlo quita la isla o
  devuelve el entreno a "Por colocar".
- **Ajustes, Calendario**: sección propia, con acceso desde la Semana, para conectar, elegir calendarios, ver el último resultado y desconectar.

## Capabilities

### New Capabilities
- `mac-calendar`: permiso, elección de calendarios, lectura, escritura, vuelta de cambios y desconexión.

### Modified Capabilities
- `week-planner`: los eventos de fuera se ven y ocupan sitio.
- `integration-adapters`: la sincronización sigue apagada por defecto, pero ahora existe para este adapter.
- `integrations-screen`: la tarjeta del calendario tiene conectar y elegir calendarios.

## Impact

- **Datos**: migración 0018 de `body-os.sqlite3`, solo añade tres tablas. Los eventos de Google **no se guardan**: se leen al
  mostrar la semana. Una versión anterior de la app no abrirá la base ya migrada.
- **Permisos**: permiso de Calendario de macOS (acceso completo; el de solo escritura no deja leer) con su texto en
  `Info.plist`, y seis comandos nuevos en `main-window`.
- **Dependencia con acceso nativo**: `objc2-event-kit` 0.3.x, solo en macOS. Misma familia que ya usa Tauri.
- **Seguridad**: CSP y red de la app sin cambios.
- **Privacidad**: el título y la hora de lo publicado salen hacia Google, incluidos los nombres de los entrenos. Las notas,
  las cargas, las series, las calorías y el resto de datos de salud, no.

## Fuera de alcance

- Conectar con la API de Google (OAuth).
- Windows y Linux: la tarjeta dice que solo funciona en Mac.
- Editar desde Plan OS eventos que no son suyos, invitados, avisos y eventos repetidos propios.
- Sincronizar con la app cerrada: los cambios entran al abrirla.
- Crear una isla a partir de un evento nuevo escrito a mano en el calendario "Plan OS": se ve como evento de fuera.

## Suposiciones

- El Mac tiene macOS 14 o posterior (el permiso de acceso completo es de esa versión).
- La cuenta de Google está, o se puede añadir, en Ajustes del Sistema, Cuentas de Internet.
- Islas, entrenos y estudio se publican de serie; las comidas no, para no llenar el calendario del móvil.
- Se publica desde el lunes de la semana actual hasta ocho semanas después.
- Si algo cambió a la vez en los dos lados, manda Plan OS y la app lo dice.
