## Context

Un dominio tiene un camino de módulos con tarjetas. Las sesiones a medida (`focus_session`) ya guardan minutos, partes, pausas, notas y el
tema al que pertenecen, y admiten hasta 240 minutos.

## Goals / Non-Goals

**Goals:** una hora guiada de vídeo y práctica, y saber por qué canción se va. **Non-Goals:** migraciones, control de Live, vídeos propios.

## Decisions

1. **Una sesión de taller es un módulo del camino.** El fichero del dominio gana un campo opcional `workshop` con los pasos de la práctica y el
   resultado. El bloque del módulo es la canción. Los demás dominios no cambian.
2. **Sin migración.** Se guarda como una sesión a medida del tema de su módulo, con las partes que ya existen: material (vídeo), aplicación
   (práctica) y reflexión (cierre). Está hecha si se completó su parte de práctica. Una migración 0032 chocaría con la siguiente de Learn OS.
3. **Tiempo.** El vídeo ocupa su duración, 5 minutos son para el cierre y el resto, al menos 30, para practicar. Nada se corta al cumplirse.
4. **Pasos marcados** y notas se guardan en las notas de la sesión, así que una sesión a medias se recupera entera.
5. **Continuidad.** Cada sesión enseña lo apuntado en la anterior de la misma canción (nombre, bpm, tonalidad, pendientes).
6. **Vídeos** en el catálogo de documentales, como lecciones, con el mismo ajuste de vídeos de internet y la misma página puente.
7. **Semana.** Una sesión planificada de este dominio dura 60 minutos aunque el máximo del perfil sea menor, y al empezarla abre la siguiente
   del camino. No entra en «Repartir el estudio», que reparte minutos cortos: se elige en qué días va.
8. **Música, una sola vez.** Con el dominio elegido, «Prepara tu semana» deja de sugerir la isla «Música». Las que ya existan no cambian.

## Risks / Trade-offs

- Un vídeo puede desaparecer: la sesión lo dice, deja abrirlo en el navegador o saltar a la práctica.
- Una hora puede no bastar para terminar una canción: la sesión se puede repetir y cuenta el tiempo de todas.
