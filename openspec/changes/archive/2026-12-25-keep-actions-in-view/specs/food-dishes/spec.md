## ADDED Requirements

### Requirement: Las propuestas se ven al pedirlas
Al pedir propuestas de un plato, la app SHALL llevar la vista y el foco a las propuestas, o al aviso de que no hay ninguna.

#### Scenario: Ventana baja
- **WHEN** pulsa «Ver propuestas» y las propuestas quedan por debajo de la ventana
- **THEN** la capa se desplaza hasta ellas
