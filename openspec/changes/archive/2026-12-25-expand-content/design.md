## Context

El contenido vive en ficheros versionados que se compilan en la app. Recetas, ejercicios y retos admiten más entradas sin
cambiar código. Aprender tiene los dominios en su base, sembrados por una migración.

## Goals / Non-Goals

**Goals:** más contenido útil, revisado y con licencia clara, sin cambiar lo que el usuario ya tiene.
**Non-Goals:** pantallas nuevas, contenido desde la red, comandos nuevos.

## Decisions

1. **Dominios sin migración.** Se añaden al preparar la conexión, solo si no existen. Una migración 0032 chocaría con la
   siguiente de Learn OS al copiar sus datos. También cubre las copias restauradas, que pasan por la misma preparación.
2. **Nombre ya usado.** Si el usuario creó un dominio propio que se llama igual, el suyo no se toca y el de la app se llama
   «Economía (Plan OS)».
3. **Vídeos de YouTube.** Cada id se comprueba con el servicio oEmbed de YouTube: que existe, su título y su canal. Se descarta
   si el título o la descripción no corresponden al ejercicio. No se puede ver el vídeo desde aquí: se dice en el informe.
4. **Ilustraciones** de Workout Guide (CC BY-SA 4.0), la fuente ya usada, con el mismo script y revisadas en hoja de contacto.
5. **Fotos de recetas** de Wikimedia Commons, solo CC0, dominio público, CC BY o CC BY-SA. Se miran una a una: la foto tiene que
   ser de ese plato.
6. **Ejercicios nuevos con `only_on_request`.** Salen al buscarlos o elegirlos. Así ningún plan ni propuesta cambia solo.
7. **Tarjetas.** Los dominios nuevos usan los tipos generales «idea» y «nota», que ya exigen fuente, y los ejercicios de repaso
   generales. No hacen falta tipos ni formatos nuevos.
8. **Nutrientes** calculados de los ingredientes, como siempre. Un ingrediente nuevo se toma del catálogo USDA incluido.

## Risks / Trade-offs

- Un vídeo puede desaparecer de YouTube → la app ya avisa y ofrece abrirlo en el navegador.
- Listas más largas → el orden y los filtros los mejora el hilo del repaso, avisado de los tamaños.
- Errores de hecho en 288 tarjetas → cada una se contrasta con su fuente antes de entrar.
