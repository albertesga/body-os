## Context

Los estilos de cada módulo son hojas globales. Al unir las apps, tres clases de Aprender (`.goals`, `.plate`, `.preview`)
coinciden con las de Cuerpo. La búsqueda de alimentos ordena solo por la relevancia del índice de texto.

## Decisions

- **Clases con dueño**: se renombran las de Aprender y Comida que coinciden. Un test lee las hojas y falla si una clase con
  regla propia en `food.css` o `learn.css` también la tiene en las de Cuerpo, salvo las que se comparten a propósito.
- **Orden de los alimentos**, en SQL y sin tablas nuevas:
  1. Con texto: los que empiezan por lo buscado o su plural, los que lo llevan como palabra, los que empiezan por algo
     parecido y el resto. En cada grupo, primero los conocidos (tuyos, gustados, en casa o ligados al catálogo propio de la
     app); a igualdad, los tuyos, y luego la relevancia de siempre. Uno creado por el usuario sube al primer grupo si lo lleva.
  2. Sin texto: los tuyos, los del catálogo propio y el resto, por nombre.
  No se esconde nada: solo cambia el orden.
- **Límite de errores por pantalla**: rodea el contenido, no el menú, y se vacía al cambiar de pantalla. No enseña detalles
  internos.
- **Ofertas en Hoy** solo hasta el primer entrenamiento registrado, para no insistir a quien solo quiere entrenar.
- **Respuestas tardías**: la pantalla ignora las de una petición que ya no es la última.

## Risks / Trade-offs

- El catálogo propio liga 200 alimentos; uno habitual que no esté sale detrás de los que sí → se sigue encontrando, y sube
  al decir que gusta o que está en casa.
