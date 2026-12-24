## Decisions

1. El `UPDATE` de marcas filtra por id **y** ejercicio y no toca `exercise_id`. Sin fila: "Esta marca ya no existe".
2. `insert_calendar_entry` usa una transacción, como el resto de escrituras dobles.
3. En `apply_training_plan` se cambia el orden en lugar de unir métodos: si falla la segunda escritura, la rutina
   sigue quitada y su versión nueva espera.
