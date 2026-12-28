## ADDED Requirements

### Requirement: Conectar con permiso
La app SHALL pedir el permiso de Calendario de macOS solo cuando el usuario pulse "Conectar". Sin permiso, el resto de la app
MUST seguir igual. La conexión SHALL tener su propia sección, Calendario, en Ajustes, y mientras no esté conectado la cabecera
de la Semana SHALL llevar a ella. Fuera de macOS 14 o posterior, la sección SHALL decir por qué no está disponible.

#### Scenario: Llegar desde la Semana
- **WHEN** abre la Semana sin haber conectado el calendario y pulsa "Conectar calendario"
- **THEN** se abre Ajustes, Calendario, con el botón "Conectar" a la vista; una vez conectado, la Semana ya no lo ofrece

#### Scenario: Permiso denegado
- **WHEN** el usuario pulsa "Conectar" y rechaza el permiso
- **THEN** la app explica dónde activarlo en Ajustes del Sistema y la Semana funciona como antes

#### Scenario: Permiso perdido
- **WHEN** el calendario estaba conectado y macOS ya no da el permiso, por ejemplo tras instalar otra compilación
- **THEN** la app lo dice en todas las pantallas, con un botón para volver a darlo, y al darlo sigue con los calendarios que ya estaban elegidos

#### Scenario: Sin pulsar nada
- **WHEN** se abre la app sin haber conectado nunca
- **THEN** macOS no pide ningún permiso

### Requirement: Elegir calendarios
El usuario SHALL elegir qué calendarios se ven en la Semana y en cuál se escribe. El de escritura MUST admitir cambios y
MUST NOT estar entre los que se ven. Hasta elegirlo, la app MUST NOT escribir nada.

#### Scenario: Solo leer
- **WHEN** elige ver "Trabajo" y no elige dónde escribir
- **THEN** ve sus eventos y ningún calendario cambia

#### Scenario: Calendario propio ya creado
- **WHEN** aún no ha elegido nada y hay un calendario llamado "Plan OS" que admite cambios
- **THEN** aparece ya elegido para escribir, y no se escribe nada hasta que guarda

#### Scenario: Falta el calendario propio
- **WHEN** no hay ningún calendario llamado "Plan OS"
- **THEN** la app explica cómo crearlo en Google Calendar

### Requirement: Escribir solo en el calendario propio
La app SHALL publicar en el calendario elegido las islas, los entrenos con hora y, si están activados, el estudio y las comidas,
desde la semana actual hasta ocho semanas después, con su título y su hora. MUST NOT incluir notas ni datos de salud. MUST NOT
crear, cambiar ni borrar eventos de otros calendarios ni los que no creó.

#### Scenario: Entreno con hora
- **WHEN** coloca "Workout A" el miércoles a las 18:00 y dura 60 minutos
- **THEN** el calendario "Plan OS" tiene un evento "Sesión A" ese día de 18:00 a 19:00, sin nota

#### Scenario: Sincronizar dos veces
- **WHEN** se sincroniza dos veces sin cambios
- **THEN** no se crea ni se modifica ningún evento la segunda vez

#### Scenario: Evento ajeno en el calendario propio
- **WHEN** hay en "Plan OS" un evento escrito a mano
- **THEN** la app lo muestra como de fuera y no lo cambia ni lo borra

### Requirement: Traer los cambios de fuera
Mover o alargar un evento publicado SHALL mover o alargar lo que representa, con las reglas de su módulo. Si una regla lo impide,
el evento SHALL volver a su hora y la app MUST decirlo. Si cambió en los dos lados, MUST mandar Plan OS y decirlo,
también si allí se borró. Cambiar la zona horaria del Mac MUST NOT mover el plan.

#### Scenario: Mover desde el móvil
- **WHEN** el evento de "Sesión A" pasa en Google del miércoles a las 18:00 al jueves a las 19:00
- **THEN** la isla y la sesión del plan están el jueves a las 19:00

#### Scenario: Entreno terminado
- **WHEN** se mueve en Google el evento de un entreno ya terminado
- **THEN** el entreno no cambia, el evento vuelve a su hora y la app lo dice

#### Scenario: Cambio en los dos lados
- **WHEN** una isla se movió a las 17:00 en Plan OS y a las 20:00 en Google desde la última sincronización
- **THEN** queda a las 17:00 en los dos y la app lo dice

#### Scenario: Viaje
- **WHEN** el Mac pasa de Madrid a Nueva York con una isla a las 10:00
- **THEN** la isla sigue a las 10:00 y su evento se reescribe a las 10:00 de Nueva York

#### Scenario: Movida aquí y borrada allí
- **WHEN** una isla se movió en Plan OS y su evento se borró en Google desde la última sincronización
- **THEN** la isla sigue donde está y su evento se crea de nuevo

### Requirement: Borrar desde fuera
Borrar un evento publicado SHALL quitar su isla con opción de deshacer, devolver el entreno a "Por colocar" o dejar el estudio sin hora.
Una comida MUST seguir en el plan. Nunca MUST borrarse un entreno, una sesión de estudio ni una comida.

#### Scenario: Borrar un entreno en Google
- **WHEN** borra en Google el evento de "Sesión A"
- **THEN** la sesión está en "Por colocar" y sigue pendiente en Plan

### Requirement: Freno ante pérdidas
Si el calendario propio falta o no se puede leer, o si faltan a la vez más de tres eventos y más de la mitad de los publicados, la
app MUST NOT quitar nada de la Semana. SHALL pausar la sincronización y preguntar si volver a publicarlos o quitarlos.

#### Scenario: Cuenta desconectada
- **WHEN** se quita la cuenta de Google del Mac
- **THEN** la Semana conserva todo y la tarjeta dice que la sincronización está en pausa

#### Scenario: Otro calendario
- **WHEN** falta el calendario propio y elige otro vacío
- **THEN** la Semana conserva todo y se publica en el nuevo

### Requirement: Cuándo se sincroniza
Mientras su ventana se ve, la app SHALL sincronizar al abrirse, al cambiar algo del plan, cuando macOS avise de cambios y al pulsar "Sincronizar ahora", sin
bloquear la interfaz. SHALL enseñar cuándo fue la última vez y el último error. MUST NOT prometer tiempo real.

#### Scenario: Falla el calendario
- **WHEN** macOS no responde a una escritura
- **THEN** el cambio queda guardado en Plan OS, se reintenta en la siguiente sincronización y la tarjeta enseña el error

### Requirement: Desconectar
Desconectar SHALL parar la sincronización y preguntar si se quitan del calendario los eventos publicados. Lo planificado MUST
quedar igual en los dos casos.

#### Scenario: Quitar lo publicado
- **WHEN** desconecta y elige quitar los eventos
- **THEN** desaparecen los que creó la app, los escritos a mano siguen y la Semana no cambia
