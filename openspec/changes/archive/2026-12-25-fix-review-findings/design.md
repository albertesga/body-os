## Decisiones

- **Deshacer**: la fila quitada se guarda en memoria en Rust (las 20 últimas) y se vuelve a insertar tal cual, con su id.
  Volver a planificarla desde la interfaz usaba la última versión del plato, fallaba si estaba archivado y perdía si se había
  saltado. Se olvida al cerrar la app o al cambiar todos los datos, igual que el aviso.
- **Lo comprado**: si en casa hay una cantidad, la cubre lo de casa y la línea vuelve a la calculada. Si en casa no se sabe
  cuánto hay, la línea guarda lo comprado, porque restarlo de un número que no existe sería inventarlo. Límite aceptado: si se
  come eso y luego se añade otra comida con lo mismo esa semana, la lista cuenta como disponible lo que se compró.
- **«Me da igual»**: solo se apunta si otro gusto más amplio le tocaría; si no, basta con quitar el suyo.
- **Precio al proponer platos**: `purchase_use` y `cost_of`, las mismas funciones de Gasto. Un kilo sin piel ni hueso cuesta más
  que un kilo comprado, y de lo que se pesa ya cocinado sin rendimiento no se sabe el precio.
