## Context

`Exercise.tutorial` admite un solo vídeo. El servidor local solo sirve los ids del catálogo.

## Decisions

1. **Campo `more_tutorials`**, lista opcional con la misma forma que `tutorial`. Los datos actuales siguen valiendo y la pantalla
   de una ficha con un solo vídeo no cambia.
2. **Elegir por id, comprobado en Rust.** La interfaz pide el vídeo con el id que recibió del catálogo; Rust comprueba que es de
   ese ejercicio. Sin id, el primero.
3. **Pantalla sencilla.** Con dos vídeos, debajo de «Ver tutorial» aparece la lista con título y canal. Nada más.
4. **Comprobación de vídeos** con oEmbed: existe, se puede incrustar, título y canal. No se pueden ver desde aquí: se dice en el
   informe.
5. **Ilustraciones** de Workout Guide y Everkinetic (CC BY-SA 4.0), las fuentes ya usadas, miradas una a una. Si el dibujo no es de
   ese ejercicio, el ejercicio no entra.
6. **`only_on_request`** en los nuevos: ningún plan ni propuesta cambia solo.

## Risks / Trade-offs

- Un vídeo puede desaparecer de YouTube → la app ya avisa y ofrece abrirlo en el navegador.
- Ejercicios exigentes (overhead, Zercher, dominada con toalla) → nivel, requisitos y aviso de parar si hay dolor.
