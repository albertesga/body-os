## Decisiones

1. **Cambio de un solo día = lista propia de la entrada.** `calendar_entry_item` guarda la lista completa de
   ejercicios de esa entrada, con las mismas reglas que una rutina. Si existe, manda sobre la rutina al
   mostrar, empezar y contar volumen. No crea versiones de la rutina ni rutinas ocultas.
2. **Guardar el patrón conserva lo que sigue encajando.** Antes borraba todas las entradas futuras del patrón
   y las volvía a crear. Ahora solo borra las que ya no están en el patrón y añade las que faltan. Una entrada
   movida, con registro o con ejercicios propios no se toca nunca.
3. **Quitar una actividad de una semana se recuerda** en `calendar_pattern_skip`, para que no vuelva al
   editar la semana tipo. Si esa actividad sale del patrón, el recuerdo se borra: al volver a ponerla
   aparece en todas las semanas.
4. **Qué cuenta como fuerza.** Una entrada con rutina cuenta para el mínimo de 2 si al menos la mitad de sus
   ejercicios son de fuerza (cualquier tipo que no sea movilidad ni pliometría). Es un criterio de producto. El
   tipo guardado sigue siendo `strength`: cambiarlo obligaría a rehacer la tabla.
5. **Guardado inmediato en la semana tipo**, sin botón: quitar y añadir son reversibles con un toque.
6. El pádel dura 90 minutos por defecto. Otra duración, título o tipo: "Otra actividad".

## Riesgos

- Lo que se quitó a mano antes de esta versión no está anotado: puede volver la primera vez que se guarde la
  semana tipo, y basta con quitarlo otra vez.
- Quitar una rutina de la lista conserva sus sesiones movidas o cambiadas a mano, igual que al cambiar el patrón.
- Migración solo aditiva: la base de Tito ya está en la 0014. Se prueba desde la 14 con datos.
