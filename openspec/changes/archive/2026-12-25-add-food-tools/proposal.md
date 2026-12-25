## Why

Comida cubre el día a día con las recetas incluidas. Falta lo que en Food OS sirve para comer a tu manera: platos
propios, apuntar lo que no estaba planificado, saber qué hay en casa y ver cómo vas a lo largo del tiempo. Con esto Food
OS deja de hacer falta.

## What Changes

Todo entra en las pantallas que ya existen, sin destinos nuevos en el menú. Lo de cada día no gana pasos.

- **Recetas** pasa a tener cuatro pestañas:
  - *Recetas*: la galería de ahora, más «Con lo que tengo».
  - *Mis platos*: crear un plato, adaptar una receta, ajustarlo a tu objetivo o pedir que la app lo proponga.
  - *Alimentos*: buscar, ver la ficha y añadir los tuyos con los datos de la etiqueta. En la ficha está todo lo de ese
    alimento: si te gusta, si lo tienes en casa, su precio y sus valores.
  - *Cocinar para varios días*: qué cocinar de una vez para las comidas elegidas, y qué queda preparado.
- **Semana**: repetir una comida otro día, planificar tus platos y guardar la semana como plantilla.
- **Hoy y Nutrición**: apuntar algo que has comido, ajustar cantidades y corregir o anular lo apuntado.
- **Compra** pasa a tener tres pestañas: *Lista*, *En casa* y *Gasto*. La lista descuenta lo que hay, deja cambiar
  cantidades y se guarda en un fichero.
- **Nutrición**: detalle de cada día con todos los nutrientes, evolución por periodos, informes semanal y mensual en
  PDF o CSV, y los objetivos que faltan (hidratos, grasa, fibra, verdura, fruta y micronutrientes).
- **Días que entrenas**: si quieres, suma energía o hidratos al objetivo de los días con sesión en Cuerpo.
- **Ajustes → Comida**: gustos, exclusiones, reparto entre comidas, variedad y *Tus datos* (importar, exportar, copia,
  restaurar y borrar).

## Capabilities

### New Capabilities
- `food-dishes`: platos propios, ajuste al objetivo y propuestas.
- `food-database`: buscar alimentos, su ficha y los alimentos propios.
- `food-tastes`: gustos, exclusiones y sugerencias.
- `food-log`: apuntar lo comido, corregir y anular.
- `food-pantry`: lo que hay en casa.
- `food-costs`: precios y gasto estimado.
- `food-batch-cooking`: cocinar para varios días y conservación.
- `food-templates`: plantillas y repetir comidas.
- `food-targets`: objetivos completos, reparto y días que entrenas.
- `food-reports`: evolución e informes.
- `food-data`: importar, exportar, copia, restauración y borrado.

### Modified Capabilities
- `food-recipes`: «Con lo que tengo».
- `food-shopping`: descuento de lo que hay en casa, detalle de cada línea y fichero.
- `food-nutrition`: detalle del día.

## Impact

- **Datos**: ninguna migración. `food.sqlite3` ya tiene todas las tablas. La base de Cuerpo solo se lee, para saber qué
  días entrenas.
- **Ficheros**: solo los que el usuario elige en el diálogo del sistema. La pantalla nunca recibe ni envía rutas.
- **Red**: ninguna. Los enlaces a las fuentes de conservación se abren en el navegador, solo al pulsar.
- **Permisos**: unos 60 comandos nuevos en `main-window`, todos propios. Ningún plugin nuevo. CSP sin cambios.
- **Dependencias**: ninguna nueva. El PDF y el ajuste de cantidades ya vienen con el motor.

## Suposiciones

- Una comida planificada con un plato propio ocupa 30 minutos, como las demás.
- Un plato no se borra, porque los días en que se comió lo necesitan: se archiva y deja de verse.
- Lo que hay en casa baja al registrar una comida planificada. Food OS no lo hacía, y la lista de la semana siguiente
  contaba con comida ya gastada.
- «Día que entrenas» es un día con una sesión de Cuerpo planificada o hecha. Una saltada no cuenta.

## Fuera de alcance

- Peso y medidas, Apple Salud y el conector con Body OS: ya están en Cuerpo.
- Varias listas de la compra a la vez: hay una por semana. Las de Food OS se conservan y salen al exportar.
- «Generar semana» desde plantillas y platos: lo cubren «Crear mis comidas» y las plantillas.
- El dibujo del plato, arrastrar ingredientes y los pesos manuales del generador.
- Leer códigos de barras, buscar productos en internet y precios de tiendas.
