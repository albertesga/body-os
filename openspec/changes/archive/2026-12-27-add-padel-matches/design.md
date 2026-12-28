## Decisiones

- **Un partido es una `calendar_entry`** de tipo `sport` y título «Pádel», más una fila en `padel_match`. Así el plan, la Semana, Hoy, la copia y el
  calendario del Mac funcionan sin un tipo nuevo. La hora vive en su isla (`plan_island`), con el tema Cuerpo, y la descripción en `calendar_entry.note`.
- **Tabla** `padel_match(calendar_entry_id PK → calendar_entry ON DELETE CASCADE, opponents, outcome, sets, created_at, updated_at)`. `outcome` es
  `won`, `lost`, `draw` o nulo; `sets` es texto normalizado («6-4 3-6 7-5»), siempre desde el punto de vista del usuario. Hay sets solo si hay `outcome`.
- **El ganador sale de los sets, en Rust**: más sets ganados, ganado; menos, perdido; los mismos, empate. Con sets no se puede elegir otra cosa. Se
  admiten de 1 a 5 sets de 0 a 30 juegos cada uno, para que quepan súper desempates y partidos sin terminar; un set igualado no cuenta para nadie.
- **Con resultado, la entrada queda completada**; quitarlo la deja pendiente. Un partido de un día futuro no admite resultado. Reabrirlo u omitirlo
  desde Plan o la Semana se rechaza mientras tenga resultado, para no perderlo sin querer.
- **Guardar es una sola transacción**: entrada, isla y partido, o nada.
- **Sin repetidos**: si ese día hay un pádel sin datos de partido, pendiente o hecho, sin hora o a la misma hora, el partido nuevo lo usa en vez de crear otro.
- **La semana tipo no lo toca**: cambiarla conserva los pádel con datos de partido.
- **Pendiente y pasado** no es jugado ni perdido: sale en «Falta el resultado».
- **Menú**: «Partidos» va al final de Cuerpo y sin atajo, para que ⌘1…⌘9 sigan como están.

## Marcha atrás

Borrar `padel_match` y poner `user_version` a 18. Las entradas se quedan en el plan como pádel normal.
