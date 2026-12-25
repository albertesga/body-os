## Context

El motor de Food OS está entero en `crates/food`, con sus pruebas. Faltan los comandos y las pantallas. Food OS reparte
esto en once pantallas y unos 150 comandos; aquí se agrupa en las tres de Comida, Semana, Hoy y Ajustes.

## Goals / Non-Goals

**Goals:** todo lo que Food OS sabe hacer con la comida, al alcance desde donde se necesita, sin añadir destinos al menú.
**Non-Goals:** cambiar los cálculos del motor, migraciones, red, IA, copiar las pantallas de Food OS.

## Decisions

1. **Dónde vive cada cosa.** Recetas responde a «qué como», Compra a «qué tengo y qué falta», Nutrición a «cómo voy».
   Las pestañas nuevas van detrás de lo de siempre, que sigue siendo lo primero que se abre.
2. **Una ficha por alimento.** Gusto, casa, precio, minutos de preparación y valores están en la misma ficha. En Food OS
   estaban en cinco pantallas.
3. **El plato es una lista, no un lienzo.** Cada ingrediente tiene su cantidad y un candado. Los totales los calcula Rust
   a cada cambio. «Ajustar a mi objetivo» y «Propónmelo» devuelven una propuesta con el antes y el después; nada cambia
   hasta aceptarla.
4. **Los niveles del generador se reducen a una pregunta:** qué se prioriza (equilibrado, más proteína, más fibra, gastar
   menos, pocos ingredientes, lo que hay en casa). Los pesos los pone el motor.
5. **Archivar un plato** es ponerle la etiqueta `archivado`. El motor no borra platos y así no hace falta una migración,
   que chocaría con la siguiente de Food OS al copiar sus datos.
6. **Días que entrenas.** La regla se guarda en Comida y es del usuario. Los días salen de Cuerpo en cada consulta y se
   dejan en una tabla temporal de la conexión, que no llega al fichero: no hay copia que se quede vieja ni escritura
   entre bases. La regla solo suma. Las de Food OS que restan se respetan, sin bajar nunca de 800 kcal.
7. **Corregir** anula el registro y crea otro, como en el motor. El original se conserva.
8. **Estimado o pesado.** Al apuntar algo se elige una vez; Nutrición lo distingue con texto, no solo con color.
9. **Conservación.** Solo las fichas oficiales del motor, con su fuente y fecha. Sin plazo en la fuente no hay plazo en
   la app.
10. **Gasto.** Solo con precios que escribe el usuario. Un total con precios que faltan dice cuántos faltan.
11. **Ficheros.** El mismo mecanismo que Aprender: el diálogo lo abre Rust y la pantalla recibe el nombre y un número de
    elección. Se comparte el código de `learn/files.rs` en vez de copiarlo.
12. **En casa baja al comer.** El registro y lo que resta van en la misma transacción y con la misma hora, y así
    deshacer sabe qué devolver sin una columna nueva. El historial no se modifica: devolver es otro movimiento.
13. **Copias.** Una copia es la base entera comprimida (de 65 a 7 MB con los alimentos incluidos), con el mismo formato
    que en Aprender: un ZIP con su manifiesto y sus huellas. Antes de restaurar se comprueba con `crates/adopt` (tablas,
    disparadores y versión). Restaurar y borrar guardan otra en `food-backups/`, al lado de la base, y piden escribir una palabra que
    Rust vuelve a comprobar. Al borrar, los alimentos incluidos se vuelven a preparar en segundo plano.
14. **Informes.** Se leen en pantalla y se guardan en PDF o CSV. Sin notas, puntuaciones ni conclusiones médicas.

**En Rust:** comandos, ficheros, copias, días de entreno, propuestas y todos los totales.
**En el frontend:** pantallas, filtros de listas ya cargadas y el borrador del plato mientras se edita.

**Capabilities:** los comandos nuevos en `main-window`, con prefijo `food_`. **CSP y plugins:** sin cambios.

**Migraciones:** ninguna. Para volver atrás basta con la versión anterior de la app.

## Risks / Trade-offs

- [Muchas funciones] → plegadas o detrás de una pestaña; el recorrido diario se comprueba sin pasos de más.
- [Restaurar o borrar cambia también las comidas de la Semana] → se dice antes de confirmar y hay copia previa.
- [Un alimento propio con datos mal copiados falsea los totales] → la ficha avisa si la energía no cuadra con los macros
  y dice que el dato es del usuario.
- [Sumar energía los días de entreno] → apagado por defecto y sin cantidad sugerida: la decide el usuario.
- [El ajuste puede no tener solución] → se dice qué objetivo no se alcanza, sin dar una cantidad falsa.
- [Sin probar en macOS real] → se revisa en Chromium con datos de prueba y se dice en el PR.
