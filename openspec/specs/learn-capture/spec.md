# learn-capture Specification

## Purpose

Apuntar una idea en segundos desde cualquier pantalla y ordenarla después.

## Requirements

### Requirement: Apuntar en segundos
El usuario SHALL poder guardar una idea con un solo texto desde cualquier pantalla de la app, con un botón en Aprender o
con el teclado. Dominio, tipo, enlace, minuto y notas SHALL ser opcionales. Lo apuntado MUST conservarse al cerrar la app.

#### Scenario: Solo texto
- **WHEN** pulsa Ctrl+J en Semana, escribe "to cut corners" y guarda
- **THEN** queda en Por ordenar y sigue en Semana

#### Scenario: Vacío
- **WHEN** guarda sin escribir nada
- **THEN** la app lo dice y no guarda

### Requirement: Por ordenar
Biblioteca SHALL mostrar lo apuntado aparte de las tarjetas y decir cuánto espera. Cada apunte SHALL poder convertirse en
tarjeta con sus datos ya puestos, guardarse como fuente, dejarse para más tarde, archivarse o borrarse. Un apunte MUST NOT
salir en sesiones ni repasos.

#### Scenario: Convertir en tarjeta
- **WHEN** convierte "to cut corners" en una expresión y la guarda
- **THEN** la tarjeta está en Inglés y el apunte pasa a ordenado, unido a ella

#### Scenario: Cancelar
- **WHEN** abre la conversión y la cierra sin guardar
- **THEN** el apunte sigue por ordenar

#### Scenario: Más tarde
- **WHEN** lo deja para dentro de una semana
- **THEN** no aparece hasta ese día

#### Scenario: Borrar con tarjetas
- **WHEN** intenta borrar un apunte del que ya salió una tarjeta
- **THEN** la app no lo borra y ofrece archivarlo

### Requirement: Apuntes repetidos
La app SHALL avisar de los apuntes que parecen el mismo y poder juntarlos sin perder el contenido de ninguno.

#### Scenario: Mismo enlace
- **WHEN** apunta dos veces el mismo enlace
- **THEN** ve que se repite y puede juntarlos en uno
