## Why

Tito pide «un repaso añadiendo más ejercicios, con más vídeos» (2026-12-30). Hoy hay 285 ejercicios. Todos tienen tutorial, pero
solo uno por ejercicio, y 21 son en inglés. Faltan variantes habituales con banda, multipower, landmine, polea y mancuerna.

## What Changes

- **54 ejercicios nuevos, hasta 339**, cada uno con ilustración, técnica y tutorial:
  - *Banda (9)*: tirón a la cara, jalón, sentadilla, abducción sentado y de pie, leñador, almeja, hip thrust y patada de glúteo.
  - *Espalda (5)*: jalón ancho, jalón supino, dominada supina con lastre, con toalla y en L.
  - *Pecho y hombro (7)*: fondos en máquina, flexión «máquina de escribir», aperturas inclinadas, press inclinado en multipower,
    press a una mano, elevación frontal con disco y rotación interna en polea.
  - *Brazos (8)*: drag curl, Zottman, martillo cruzado, curl en máquina, rompecráneos con mancuernas, press Tate, extensión en
    polea supina y a una mano.
  - *Pierna (12)*: sentadilla Zercher, al cajón, overhead, landmine, con cinturón, a una pierna al cajón y pistol asistida;
    zancada con barra, con déficit y en multipower; split squat con el pie delantero elevado y búlgara en multipower.
  - *Cadena posterior (7)*: hip thrust con mancuerna, frog pump, rumano con kettlebell, landmine y multipower, sumo con mancuernas y curl femoral de pie.
  - *Tronco (4)*: Pallof medio arrodillado, toques de talón, crunch con disco y rodillas al pecho con pelota.
  - *Acondicionamiento (2)*: sprawl y cuerdas de batalla.
- **Segundo vídeo en al menos 60 ejercicios básicos** que ya están (sentadilla, press, peso muerto, dominada, remo…), centrado en
  la técnica o en los errores comunes. En la ficha y en la sesión se elige cuál ver.
- **Tutorial en español** en lugar del inglés donde haya uno que corresponda.

## Capabilities

### Modified Capabilities
- `exercise-library`: 54 ejercicios nuevos, que no entran solos en los planes.
- `exercise-videos`: un ejercicio puede tener más de un tutorial.

## Impact

- **Datos**: solo cambia el catálogo incluido en la app. Ningún id cambia ni desaparece y no hay migraciones. Lo guardado por el
  usuario no se toca.
- **Comandos**: `get_tutorial_url` y `open_tutorial_in_browser` reciben, además del ejercicio, qué vídeo de su lista se pide.
  Rust solo acepta los del catálogo de ese ejercicio.
- Sin permisos ni conexiones nuevas: YouTube, solo al pulsar y con el ajuste actual.

## Fuera de alcance

- Máquinas de cardio (remo, bici, cinta, elíptica): piden registrar distancia y ritmo. Sería otro cambio.
- Guardar los vídeos dentro de la app: la licencia de YouTube no lo permite.

## Cambio sobre lo aprobado

- Al mirar los dibujos en grande, tres no eran del ejercicio (patada en máquina, hiperextensión inversa y gemelo tipo burro). Por
  la regla 5 del diseño no entran. En su lugar: patada de glúteo y abducción de pie con banda, y dominada en L.

## Suposiciones

- «Más ejercicios» son los de Cuerpo.
- «Más vídeos» es uno por cada ejercicio nuevo y un segundo en los básicos, preferiblemente en español.
