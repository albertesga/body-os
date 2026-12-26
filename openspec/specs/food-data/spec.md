# food-data Specification

## Purpose

Importar y exportar los datos de Comida, guardar una copia, restaurarla y borrarlos, sin tocar el resto de la app.

## Requirements

### Requirement: Importar
SHALL poder importarse alimentos (CSV o un producto de Open Food Facts en JSON), y platos o registros exportados de Food
OS o de Plan OS. SHALL enseñar antes qué entraría, qué está mal y qué ya existe. MUST NOT cambiar nada de lo que hay, y lo
importado SHALL decir de dónde viene.

#### Scenario: Día que ya tiene registros
- **WHEN** el fichero trae registros de un día que ya tiene
- **THEN** ese día viene desmarcado y puede marcarlo

#### Scenario: Plato con el mismo nombre
- **WHEN** ya hay un "Bol de avena"
- **THEN** entra como "Bol de avena (importada)" y el suyo no cambia

#### Scenario: Fichero cambiado
- **WHEN** el fichero cambia entre la vista previa y la confirmación
- **THEN** no se importa y la app pide elegirlo de nuevo

#### Scenario: Licencia
- **WHEN** importa un producto de Open Food Facts
- **THEN** ve su licencia antes de aceptar y la ficha la conserva

### Requirement: Exportar
SHALL poder guardar en CSV o JSON los alimentos, platos, planes, registros y objetivos, y todo junto en un ZIP. SHALL
avisar antes de que el fichero lleva datos de salud sin cifrar. Un dato que falta MUST salir vacío, no como cero, y en CSV
un texto MUST NOT actuar como fórmula.

#### Scenario: Registros de enero
- **WHEN** exporta los registros de enero en CSV
- **THEN** hay una fila por ingrediente, con sus unidades, y también los anulados

#### Scenario: Fórmula
- **WHEN** un plato se llama "=1+1" y lo exporta en CSV
- **THEN** la hoja de cálculo enseña ese texto, sin calcularlo

### Requirement: Copia y restauración
SHALL poder guardar una copia completa de Comida y restaurarla. Antes de restaurar SHALL comprobarla entera, enseñar su
fecha y pedir una palabra escrita, y SHALL guardar una copia de lo que había. Solo MUST afectar a Comida, incluidas sus
comidas de la Semana.

#### Scenario: Ida y vuelta
- **WHEN** hace una copia, registra una cena y restaura
- **THEN** la cena vuelve a estar pendiente y los entrenos no cambian

#### Scenario: Copia que no sirve
- **WHEN** elige un fichero dañado, de otra app o de una versión posterior
- **THEN** la app dice por qué no sirve y nada cambia

#### Scenario: Sin la palabra
- **WHEN** no escribe la palabra pedida
- **THEN** no se restaura, aunque se llame al comando directamente

### Requirement: Borrar los datos de Comida
SHALL poder borrar todos los datos de Comida escribiendo una frase, con una copia previa salvo que diga que no la quiere.
Los entrenos, las islas y Aprender MUST quedar iguales, y el fichero de Food OS MUST NOT tocarse.

#### Scenario: Borrado
- **WHEN** escribe la frase y confirma
- **THEN** Comida vuelve a su alta, la Semana pierde sus comidas y todo lo demás sigue igual

#### Scenario: Alimentos incluidos
- **WHEN** termina de borrar
- **THEN** los alimentos de la app se vuelven a preparar sin parar el resto
