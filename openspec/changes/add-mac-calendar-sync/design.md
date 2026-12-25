## Context

La Semana se compone en `src-tauri/src/week.rs` a partir de tres bases (`body-os`, `food`, `learn`). Google Calendar puede
alcanzarse por su API o por el calendario de macOS.

| | Calendario de macOS | API de Google (OAuth) |
|---|---|---|
| Red en la app | Ninguna | Hay que abrirla |
| Secretos | Ninguno | Token en el llavero y un proyecto de Google Cloud |
| Caducidad | No | En pruebas, a los 7 días. En producción sin verificar, aviso de "app no verificada" y tope de 100 usuarios |
| Rapidez | La que marque macOS: de segundos a varios minutos | Inmediata |
| Otros calendarios | iCloud y Exchange también | Solo Google |
| Sistemas | Mac | Todos |

Fuentes: [audiencia de OAuth](https://support.google.com/cloud/answer/15549945),
[niveles de acceso al calendario, TN3152](https://developer.apple.com/documentation/technotes/tn3152-migrating-to-the-latest-calendar-access-levels),
[retraso con Google](https://developer.apple.com/forums/thread/766375).
Una organización de Google Workspace puede tener una app interna; no se ha explorado porque obligaría igualmente a abrir la red.

## Goals / Non-Goals

**Goals:** no pisar reuniones, ver el plan en el móvil y poder moverlo desde allí, sin poner en riesgo ningún otro calendario.

**Non-Goals:** ser un cliente de calendario, sincronizar con la app cerrada, soportar otros sistemas.

## Decisions

1. **EventKit**, por la tabla. Alternativa descartada: OAuth.
2. **Un calendario propio para escribir.** La app solo crea, cambia y borra eventos que ella creó, en el calendario elegido, y
   lo comprueba antes de cada escritura. Desde el Calendario de Apple no se pueden
   crear calendarios de Google ([ayuda de Google](https://support.google.com/calendar/answer/99358)), así que el usuario crea "Plan OS" en Google Calendar una vez y lo elige aquí. La tarjeta lo explica y enlaza a la página.
   No se puede elegir como destino un calendario de solo lectura ni uno que ya se esté leyendo.
3. **Reconciliación pura** en `crates/domain/src/calendar_sync.rs`: recibe lo planificado, los enlaces guardados y lo que hay
   en el calendario, y devuelve acciones (crear, cambiar, borrar, traer, avisar). Compara tres estados: plan, calendario y lo
   último sincronizado. Sin reloj ni EventKit: se prueba en cualquier sistema.
4. **EventKit detrás de un trait** (`CalendarStore`) en el crate `crates/mac-calendar`: adaptador real con `cfg(target_os = "macos")`,
   otro "no disponible" para el resto. El falso en memoria vive con los tests de `src-tauri/src/calendar_sync.rs`, que tiene los comandos.
5. **Enlace.** `calendar_link` guarda tipo e id del elemento, los identificadores del evento y lo último sincronizado. El
   identificador del Mac puede cambiar si la cuenta se vuelve a añadir; el del servidor no, y también sirve para encontrarlo. Nunca se
   busca por contenido: el usuario puede haber escrito uno igual, y ese no se toca. No hay clave foránea: el estudio y las comidas viven en otras bases.
6. **Traer un cambio usa las reglas de cada módulo** (`save_island`, mover comida, mover estudio). Si una regla lo impide
   (entreno terminado, menos de dos sesiones de fuerza, fuera de los límites), no se aplica: el evento vuelve a su sitio y la app lo dice.
   Un inicio fuera de los pasos de 15 minutos se conserva tal cual si el módulo lo admite.
7. **Borrar fuera.** Isla: se quita, con "Deshacer". Entreno: vuelve a "Por colocar". Estudio: queda sin hora.
   Comida: no se quita del plan; deja de publicarse hasta que se cambie.
8. **Freno de seguridad.** Si el calendario propio no aparece, no se puede leer o faltan de golpe más de tres eventos y más de la
   mitad de los publicados, no se quita nada: se pausa y se pregunta. Una cuenta caída no puede vaciar la semana.
   Tras elegir otro calendario, reconectar o recuperar uno que faltaba (`relinking`), un evento que no está se publica de nuevo y
   nunca se toma por borrado, hasta completar una sincronización.
9. **Cuándo.** La interfaz pregunta al abrirse, al volver a la ventana y cada 10 segundos mientras se ve, y Rust solo trabaja si
   cambió el plan, si macOS avisó de cambios (`EKEventStoreChanged`, que llega a decenas: así se agrupan) o si pasaron cinco
   minutos; también con "Sincronizar ahora". No hacen falta eventos de Tauri ni otro permiso. Un solo hilo con el `EKEventStore`; nunca bloquea la interfaz.
10. **Qué ocupa.** Un evento con hora ocupa salvo que esté marcado como disponible, cancelado o rechazado. Los de todo el día
    se ven arriba y no ocupan. Uno que cruza la medianoche se parte en dos. Las horas se pasan a la zona local.
    El plan guarda horas civiles: si el Mac cambia de zona (`zone`), los eventos se reescriben a la hora del plan y no al revés.
11. **Los de fuera no se guardan ni van a informes.** Su título solo está en memoria mientras se ve la semana. En los registros
    de errores nunca aparecen títulos.
12. **Diseño.** Gris neutro, sin color de tema, con el nombre del calendario en el detalle y un nombre accesible que dice que es de fuera.

**En Rust:** todo lo anterior. **En el frontend:** pintar los eventos, la tarjeta y los avisos.

**Comandos nuevos:** `get_calendar_sync`, `connect_calendar`, `save_calendar_sync`, `sync_calendar`,
`resolve_calendar_pause`, `disconnect_calendar`. `get_week` devuelve además `external` y `external_status`.
**Capabilities:** esos seis en `main-window`. **CSP:** sin cambios.
**`Info.plist`:** `NSCalendarsFullAccessUsageDescription`. Con firma y *hardened runtime* hará falta además el entitlement
`com.apple.security.personal-information.calendars`; hoy el proyecto no firma, así que no se añade.

**Migración 0018** (aditiva; se revierte borrando las tres tablas y volviendo a `user_version` 17):

```sql
CREATE TABLE calendar_sync (             -- una sola fila
    id INTEGER PRIMARY KEY CHECK (id = 1),
    connected INTEGER NOT NULL CHECK (connected IN (0, 1)),
    target_calendar_id TEXT NULL,        -- calendario propio donde se escribe
    publish_study INTEGER NOT NULL DEFAULT 1 CHECK (publish_study IN (0, 1)),
    publish_meals INTEGER NOT NULL DEFAULT 0 CHECK (publish_meals IN (0, 1)),
    paused_reason TEXT NULL,
    last_sync_at TEXT NULL,
    relinking INTEGER NOT NULL DEFAULT 0 CHECK (relinking IN (0, 1)),
    zone TEXT NULL,                      -- zona horaria de la última sincronización
    updated_at TEXT NOT NULL
) STRICT;

CREATE TABLE calendar_read (             -- calendarios que se ven en la Semana
    calendar_id TEXT PRIMARY KEY
) STRICT;

CREATE TABLE calendar_link (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('island', 'study', 'meal')),
    item_id INTEGER NOT NULL,
    event_id TEXT NOT NULL,
    external_id TEXT NULL,
    title TEXT NOT NULL,                 -- lo último sincronizado
    date TEXT NOT NULL,
    start_min INTEGER NOT NULL CHECK (start_min BETWEEN 0 AND 1439),
    duration_min INTEGER NOT NULL CHECK (duration_min BETWEEN 1 AND 1440),
    muted INTEGER NOT NULL DEFAULT 0 CHECK (muted IN (0, 1)),
    updated_at TEXT NOT NULL,
    UNIQUE (kind, item_id)
) STRICT;
```

## Risks / Trade-offs

- **Probado en un Mac** (macOS 15.7.9, cuenta de Google, 2026-12-25) con un programa mínimo: permiso, leer, crear, mover en Google y
  borrar. Los identificadores no cambiaron. Lo creado llegó a Google en unos 2 minutos; lo movido en Google tardó 19 minutos en
  llegar al Mac (una sola medición). Sin probar allí: eventos repetidos, cambios a la vez en los dos lados y la app completa.
- macOS puede tardar minutos en traer lo de Google y la app no puede forzarlo → se enseña la hora de la última sincronización y dónde se ajusta
  la frecuencia ([Calendario, Ajustes, Cuentas](https://support.apple.com/guide/calendar/change-accounts-settings-in-calendar-on-mac-icl26669/mac)).
- Una app sin firma estable puede hacer que macOS vuelva a pedir el permiso tras cada versión → comprobado: con firma ad hoc lo pide en cada compilación; con un certificado estable no se ha probado.
- Un evento de la app que el usuario convierta en repetido en Google solo se cambia o borra en una de sus repeticiones → sin resolver.
- Una escritura que tarda más de 20 segundos se da por fallida: si no había empezado no se hace, y si crea el evento tarde se borra.
- Restaurar una copia de Aprender cambia ids → un enlace que no cuadra se deshace y se publica de nuevo, sin duplicar.
- Volver a una copia de todo Plan OS marca `relinking`, así que no se quita nada. Lo publicado después de esa copia se queda en el
  calendario sin enlace, como un evento de fuera → se borra a mano.
- El paquete que sale de `tauri build` lleva solo la firma del enlazador, sin el `Info.plist`, y macOS puede no pedir bien el permiso →
  al instalarlo a mano se firma entero en ese Mac (`codesign -f -s -`), como en la prueba. El repositorio sigue sin firmar nada.
