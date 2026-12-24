## MODIFIED Requirements

### Requirement: Pantalla de informes
La app SHALL tener una pantalla Informes que abre el último guardado y permite generar uno mensual
o anual, listar los guardados con tipo, periodo y fecha de generación, abrirlos, exportarlos y
borrarlos con confirmación. Un informe SHALL empezar con un vistazo y mostrar sus secciones
plegadas, con un control para desplegarlas todas. Abrirlo MUST mostrar su instantánea, no datos
recalculados.

#### Scenario: Generar y abrir
- **WHEN** el usuario elige noviembre de 2026 y pulsa "Generar informe mensual"
- **THEN** el informe aparece en la lista con su fecha de generación y se abre con sus quince secciones

#### Scenario: Borrar con confirmación
- **WHEN** el usuario pulsa borrar en un informe
- **THEN** la app pide confirmación y solo lo borra si confirma

#### Scenario: Entrar con informes guardados
- **WHEN** hay dos informes guardados
- **THEN** se abre el generado más recientemente sin recalcularlo

#### Scenario: Informe largo
- **WHEN** se abre un informe mensual
- **THEN** se ven el vistazo y los nombres de las secciones plegadas, y "Desplegar todo" las muestra completas

#### Scenario: Último informe ilegible
- **WHEN** el último informe guardado no se puede leer
- **THEN** la pantalla muestra el error y permite abrir otro, borrarlo o generar uno nuevo
