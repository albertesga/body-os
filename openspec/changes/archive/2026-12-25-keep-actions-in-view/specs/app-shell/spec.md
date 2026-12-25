## ADDED Requirements

### Requirement: La ventana cabe en la pantalla
Al abrirse, la ventana MUST NOT ser mayor que la zona libre de la pantalla, descontando la barra de menús, el Dock o la barra de tareas y su
propia barra de título. Si la pantalla es más grande, SHALL abrirse a 1440 × 900.

#### Scenario: Pantalla de portátil
- **WHEN** la app se abre en una pantalla donde no caben 900 px de alto
- **THEN** la ventana se abre más baja y el pie de cualquier pantalla queda a la vista

### Requirement: Terminar sin buscar el botón
En un formulario más alto que la ventana, el botón que lo guarda SHALL quedarse a la vista mientras se rellena, sin tener que bajar hasta el final.

#### Scenario: Apuntar una comida en una ventana baja
- **WHEN** abre «Apuntar algo», elige una receta y la ventana mide 612 px de alto
- **THEN** ve «Apuntarlo» sin desplazarse

#### Scenario: Nueva isla
- **WHEN** crea una isla en la Semana en un portátil
- **THEN** ve «Guardar» en el panel sin desplazarlo

### Requirement: Informes con sus acciones arriba
En un informe de Comida o de Cuerpo, guardarlo en un fichero y elegir otro periodo SHALL ir antes del contenido del informe.

#### Scenario: Guardar el informe de la semana
- **WHEN** abre Nutrición, Informes, en un portátil
- **THEN** ve «Guardar en PDF» sin bajar hasta el final del informe

### Requirement: Saber qué ha pasado al guardar
Lo que salió mal, o que ya está guardado, SHALL decirse junto al botón que guarda, en la parte que siempre está a la vista. Si el problema es de un
campo, la app SHALL llevar la vista hasta él. Un campo con el foco MUST NOT quedar tapado por el pie.

#### Scenario: Guardar los ajustes desde arriba
- **WHEN** cambia una respuesta de los ajustes de Comida y pulsa «Guardar cambios» sin bajar
- **THEN** ve «Cambios guardados.» junto al botón

#### Scenario: Falta un campo que no se ve
- **WHEN** guarda un ejercicio propio sin nombre desde el final del formulario
- **THEN** la vista y el foco van al nombre, con lo que falta escrito debajo

### Requirement: Ajustes de un módulo por apartados
Los ajustes de Comida y de Aprender SHALL repartirse en apartados con nombre, uno a la vista cada vez. Cambiar de apartado MUST NOT perder lo que se
estaba escribiendo en otro.

#### Scenario: Llegar a los datos
- **WHEN** abre Ajustes, Comida y elige «Datos»
- **THEN** ve importar, exportar y las copias sin pasar por los gustos ni por el reparto

#### Scenario: Volver a lo que escribía
- **WHEN** cambia su energía diaria sin guardar, mira «Gustos» y vuelve
- **THEN** la cantidad que escribió sigue ahí
