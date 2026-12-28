# weekly-prep Specification

## Purpose

Preparar una semana de una vez y en orden, el domingo por la tarde o el lunes por la mañana, y poder retocarla después.

## Requirements

### Requirement: Preparar la semana por pasos
La app SHALL tener una pantalla para preparar una semana, con la semana por horas siempre a la vista y siete pasos: Repetir, Pádel, Lo tuyo,
Entrenos, Estudio, Comidas y Repaso. El usuario SHALL poder ir a cualquier paso, en orden o no, y salir cuando quiera sin perder lo añadido.
SHALL poder elegir entre esta semana y la próxima. Lo añadido MUST quedar en la Semana y poder moverse, abrirse y quitarse en la propia
preparación y después.

#### Scenario: Recorrer los pasos
- **WHEN** abre la preparación y pulsa «Siguiente»
- **THEN** pasa de Repetir a Pádel, con la misma semana a la vista

#### Scenario: Abrir una isla a medias
- **WHEN** ha escrito un nombre en «Lo tuyo», abre una isla de la semana y la cierra
- **THEN** vuelve al mismo paso con lo que había escrito

#### Scenario: Domingo
- **WHEN** es domingo y abre la preparación desde la Semana actual
- **THEN** prepara la semana que empieza el lunes siguiente

#### Scenario: Salir
- **WHEN** termina en Repaso con «Ir a la semana»
- **THEN** ve en la Semana esa misma semana, con todo lo añadido

### Requirement: Repetir de la semana anterior
El paso Repetir SHALL ofrecer las islas propias de la semana anterior, marcadas, y añadir solo las que sigan marcadas, como pendientes. MUST NOT
ofrecer las enlazadas a una sesión, las de un tema archivado, las que ya están en la semana a la misma hora ni las que caerían en un día pasado.

#### Scenario: Repetir algunas
- **WHEN** la semana anterior tiene «Piano» y «Compra», quita la marca de «Compra» y pulsa repetir
- **THEN** la semana tiene «Piano» el mismo día y a la misma hora, y no «Compra»

#### Scenario: Ya repetida
- **WHEN** «Piano» ya está en la semana a esa hora
- **THEN** no se ofrece otra vez

#### Scenario: Nada que repetir
- **WHEN** la semana anterior no tiene islas propias
- **THEN** el paso lo dice y se puede seguir

### Requirement: Añadir pádel e islas a varios días
Los pasos Pádel y Lo tuyo SHALL añadir lo mismo a uno o varios días de la semana de una vez. Los días pasados MUST NOT poder elegirse. Un
partido SHALL poder añadirse sin hora y con rivales. En Lo tuyo SHALL haber sugerencias que rellenan el nombre y el tema; si el tema no existe, MUST
crearse al guardar y decirse antes; Trabajo y Personal salen ya entre los temas, sin ese aviso. Si un día falla, los guardados MUST quedarse y no repetirse al reintentar.

#### Scenario: Música tres días
- **WHEN** elige «Música», lunes, miércoles y viernes a las 20:00 y 45 minutos, y añade
- **THEN** la semana tiene tres islas «Música» a esa hora, en un tema «Música» nuevo

#### Scenario: Partido con rivales
- **WHEN** añade un partido el jueves a las 19:00 contra «Ana y Luis»
- **THEN** sale el jueves a las 19:00 en la semana y en Partidos con sus rivales

#### Scenario: Partido sin hora
- **WHEN** añade un partido el sábado sin hora
- **THEN** el paso lo muestra «sin hora», con un botón para ponérsela

#### Scenario: Sin días
- **WHEN** pulsa añadir sin elegir ningún día
- **THEN** se dice en el campo de los días y no se guarda nada

#### Scenario: Trabajo de lunes a miércoles
- **WHEN** elige «Trabajo» para lunes, martes y miércoles a las 9:00 y añade
- **THEN** la semana tiene tres islas en un tema Trabajo con su color

### Requirement: Colocar entrenos, estudio y comidas
Los pasos Entrenos, Estudio y Comidas SHALL mostrar lo que falta por colocar y proponer horas en los huecos que deja lo ya puesto. Nada MUST
guardarse sin aceptarlo. La propuesta de entrenos MUST NOT poner hora a un partido de pádel. Si Comida o Aprender no están configurados, su
paso SHALL decirlo y llevar a configurarlos.

#### Scenario: Proponer entrenos
- **WHEN** hay dos entrenos sin hora y un partido sin hora, y acepta la propuesta
- **THEN** los dos entrenos tienen hora y el partido sigue sin hora

#### Scenario: Aprender sin configurar
- **WHEN** llega a Estudio y Aprender no está configurado
- **THEN** el paso lo dice y ofrece configurarlo, y se puede seguir

### Requirement: Repaso de la semana
El paso Repaso SHALL mostrar cada día con lo que tiene y su hora, avisar de lo que se solapa y de lo que queda sin hora, y sumar el tiempo por tema
con su objetivo si lo tiene. Los eventos de otros calendarios SHALL verse como tales.

#### Scenario: Solape
- **WHEN** hay un partido el jueves a las 19:00 y «Música» el jueves a las 19:30
- **THEN** el repaso dice en los dos que se solapan

#### Scenario: Queda algo
- **WHEN** queda un entreno sin hora
- **THEN** el repaso lo dice y lleva al paso Entrenos

### Requirement: Talleres en la preparación
Con Producción musical elegida, el paso Estudio SHALL dejar añadir sus sesiones de una hora a uno o varios días de una vez, a una hora. MUST NOT
sugerirse entonces la isla "Música" en Lo tuyo, y las islas "Música" que ya existan MUST NOT cambiar.

#### Scenario: Tres sesiones
- **WHEN** elige lunes, miércoles y viernes a las 20:00 y añade
- **THEN** la semana tiene tres sesiones de Producción musical de 60 minutos a esa hora

#### Scenario: Sin el dominio
- **WHEN** no estudia Producción musical
- **THEN** el paso Estudio no cambia y Lo tuyo sigue sugiriendo "Música"
