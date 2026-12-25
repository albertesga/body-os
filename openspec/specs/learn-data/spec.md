# learn-data Specification

## Purpose

Importar y exportar los datos de Aprender, guardar y restaurar copias y borrarlo todo, sin tocar el resto de la app.

## Requirements

### Requirement: Importar tarjetas
El usuario SHALL poder elegir un fichero Markdown, CSV o JSON y ver qué tarjetas saldrían, qué errores tiene y cuáles
parecen repetidas, antes de guardar nada. MUST NOT aceptar un estado aprendido sin las respuestas que lo apoyen.

#### Scenario: Con errores
- **WHEN** el fichero tiene 10 tarjetas y 2 están mal
- **THEN** ve las 8 buenas, el motivo de las otras 2 y decide

#### Scenario: Repetidas
- **WHEN** una ya existe
- **THEN** viene desmarcada y puede marcarla

#### Scenario: Cancelar
- **WHEN** cierra la vista previa
- **THEN** no se guarda nada

### Requirement: Exportar
SHALL poder guardar todo Aprender en JSON o CSV, y sus tarjetas en Markdown o en un JSON que se puede volver a importar, en
el sitio que elija. Lo exportado MUST NOT decir en qué carpeta están los vídeos del ordenador, y en CSV un texto MUST NOT
actuar como fórmula en una hoja de cálculo.

#### Scenario: Tarjetas de vuelta
- **WHEN** exporta las tarjetas para importarlas y las importa en otro Aprender
- **THEN** aparecen allí

#### Scenario: Fórmula
- **WHEN** una tarjeta se titula "=1+1" y exporta en CSV
- **THEN** la hoja de cálculo enseña ese texto, sin calcularlo

#### Scenario: Cancelar el diálogo
- **WHEN** cierra el diálogo sin elegir
- **THEN** no se escribe ningún fichero

### Requirement: Copia y restauración
SHALL poder guardar una copia completa de Aprender y restaurarla. Antes de restaurar SHALL comprobarla entera, enseñar su
fecha y pedir una palabra escrita, y SHALL guardar una copia de lo que había. Solo MUST afectar a Aprender, incluidas sus
sesiones de estudio de la Semana.

#### Scenario: Ida y vuelta
- **WHEN** hace una copia, cambia una tarjeta y restaura
- **THEN** la tarjeta vuelve a como estaba, con sus repasos

#### Scenario: Copia dañada
- **WHEN** elige un fichero dañado o de una versión posterior
- **THEN** la app dice por qué no sirve y nada cambia

#### Scenario: Copia que no es de Aprender
- **WHEN** al fichero le faltan tablas o trae vistas o disparadores que no son de Aprender
- **THEN** la app no lo acepta y nada cambia

#### Scenario: Vídeos de otro ordenador
- **WHEN** restaura un fichero con vídeos cuya ruta no estaba ya en Aprender
- **THEN** conserva su nombre y sus notas, y pide volver a elegir el vídeo

#### Scenario: Sin la palabra
- **WHEN** no escribe la palabra pedida
- **THEN** no se restaura, aunque se llame al comando directamente

### Requirement: Borrar los datos de Aprender
SHALL poder borrar todos los datos de Aprender escribiendo una frase, con una copia previa salvo que diga que no la
quiere. Las sesiones de estudio de la Semana son datos de Aprender y se borran con ellos. Los entrenos, las comidas y las
islas de la Semana MUST quedar iguales.

#### Scenario: Borrado
- **WHEN** escribe la frase y confirma
- **THEN** Aprender vuelve a su alta, la Semana pierde sus sesiones de estudio y todo lo demás sigue igual
