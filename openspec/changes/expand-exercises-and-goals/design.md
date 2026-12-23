## Decisions

1. **Solo adición.** Se conservan los ids; un test los compara con `published_ids.txt` (los 116 de la
   versión anterior). Sube `version` de los dos catálogos.
2. **Medios** con `scripts/exercise-media/build.py` y su `mapping.json`, revisados a mano en hoja de
   contacto. Límite de imágenes de 3 MB a 4 MB; los clips tienen el suyo en `add-exercise-videos`.
3. **Retos**: campo `art` (id de un ejercicio con ilustración) en `skills.json`, obligatorio y validado.
   Es el propio movimiento si está en la biblioteca y, si no, el más parecido: la app escribe qué
   ejercicio sale en la imagen. En la galería, los de principiante van primero.
4. **Plan**: los ejercicios de potencia o de alta exigencia (push press, jump squat, burpee, dragon
   flag, L-sit, dominada negativa, archer push-up, wall handstand push-up) llevan `only_on_request` y no entran como
   propuesta automática ni como alternativa sugerida.
5. **Cintura**: es una medida, no una práctica. `GoalDetail.measurement` quita los intentos y la pauta
   de parada, y el botón principal es "Apuntar medida".
   Una métrica sin dirección propia (peso, cintura) toma como partida la primera medida posterior al
   objetivo si no había ninguna, y la regla `goal-stalled` no la incluye.
6. **Tutoriales**: 23 de los ejercicios nuevos. `reviewed_on` es el día en que YouTube respondió con ese
   título y canal; en algunos es anterior al change porque la consulta devolvió una copia guardada.
7. **Rust / IPC / CSP / migraciones**: solo los campos nuevos y sus validaciones.

## Risks / Trade-offs

- Contenido técnico incorrecto → revisión con `fitness-evidence-reviewer` y fuentes de las skills.
