## Context

El motor entero ya está en `crates/learn`, con sus pruebas. Faltan los comandos y las pantallas. Learn OS reparte esto
en 12 pantallas y unos 160 comandos; aquí se agrupa en las cuatro de Aprender y en Ajustes.

## Goals / Non-Goals

**Goals:** todo lo que Learn OS sabe hacer, al alcance desde donde se necesita, sin añadir destinos al menú.
**Non-Goals:** cambiar el motor, migraciones, IA, copiar las pantallas de Learn OS.

## Decisions

1. **Dónde vive cada cosa.** Biblioteca: Tarjetas, Por ordenar, Fuentes, Mapa y Documentales. Practicar: sesión a
   medida, métodos y lo ya hecho, debajo de lo que ya había. Avance: metas, sugerencias, periodo e informes. Ajustes →
   Aprender: tipos de tarjeta y datos. Lo avanzado se abre a petición; lo de cada día no cambia.
2. **Apuntar** es una capa sobre cualquier pantalla (⌘/Ctrl+J). Pide un solo texto; lo demás está plegado.
3. **Menos comandos.** Crear y editar comparten comando, y los cambios de estado también. Cada comando sigue siendo un
   caso de uso con su tipo de entrada.
4. **Rutas.** Elegir un fichero ocurre en Rust. La pantalla recibe el nombre y un número de elección que caduca con la
   siguiente; al guardar manda ese número, nunca una ruta. Las respuestas del motor que llevan ruta la cambian por el
   nombre.
5. **Vídeo del ordenador**: `bodyos-media://localhost/<clave>/video/<fuente>`. La ruta sale de la base en cada
   petición y vuelve a pasar los controles del motor (fichero normal y extensión de vídeo).
6. **YouTube propio**: el servidor local añade a sus vídeos permitidos el de una fuente cuando el usuario pulsa verla, y
   lo olvida al cerrar la app. La página admite el segundo de inicio.
7. **Reloj de visionado.** YouTube no dice por dónde va sin cargar su código, y no se carga. Como en Learn OS, un reloj
   propio marca el minuto; se puede ajustar. En los vídeos del ordenador el minuto es el real.
8. **Sesión a medida** reutiliza la sesión guiada para recordar y el ejercicio por método para practicar.
9. **Copias.** Crear, restaurar y borrar usan el motor: copia completa, comprobación antes de tocar nada y una copia
   previa de seguridad. Restaurar y borrar piden escribir una palabra, que se comprueba en Rust. Solo tocan
   `learn.sqlite3`.
10. **Mapa** con `cytoscape` cargado al abrirlo. La lista dice lo mismo que el dibujo y es la vista para teclado y
    lector de pantalla. Abre por una zona pequeña, no por toda la biblioteca.
11. **Informes.** Quedan guardados y no cambian. Se guardan en un fichero de texto (Markdown) que elige el usuario.
12. **Sin notas globales** en ninguna pantalla nueva: consumo, recuerdo y uso siguen separados.

**En Rust:** comandos, ficheros, permisos de vídeo, frases de confirmación.
**En el frontend:** pantallas, reloj de visionado, dibujo del mapa y filtros de listas ya cargadas.

**Capabilities:** los comandos nuevos en `main-window`, con prefijo `learn_`. **CSP y plugins:** sin cambios.

**Migraciones:** ninguna. Para volver atrás basta con la versión anterior de la app.

## Risks / Trade-offs

- [El minuto de YouTube es aproximado] → se dice en pantalla y se corrige a mano.
- [Restaurar sustituye los datos] → copia previa automática y palabra escrita.
- [Un vídeo del ordenador se mueve o se borra] → aviso con el nombre y opción de volver a elegirlo.
- [Muchas funciones] → plegadas por defecto; las pantallas de cada día se comprueban sin pasos de más.
- [Sin probar en macOS real] → se revisa en Chromium con datos de prueba y se dice en el PR.
