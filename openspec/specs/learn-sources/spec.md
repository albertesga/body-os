# learn-sources Specification

## Purpose

Libros, vídeos, artículos y otras fuentes, con sus citas, marcas, textos y las tarjetas que salen de ellas.

## Requirements

### Requirement: Fuentes propias
Biblioteca SHALL guardar libros, artículos, vídeos, cursos, pódcast y otras fuentes con su autor, enlace, resumen, ideas
principales y notas. SHALL separar las propias de las que vienen con los temas. Una fuente SHALL archivarse, nunca borrarse.

#### Scenario: Un libro
- **WHEN** crea un libro con título, autor y dos ideas principales
- **THEN** aparece entre las suyas y se puede abrir

#### Scenario: Enlace no válido
- **WHEN** escribe un enlace que no es http ni https
- **THEN** la app lo dice y no guarda

### Requirement: Citas y marcas
Una fuente SHALL admitir citas con capítulo y página, marcas de tiempo si es un vídeo, y textos con su procedencia. La
app MUST NOT descargar ni guardar vídeos o audios ajenos.

#### Scenario: Marca
- **WHEN** añade una marca en "12:30" con un título
- **THEN** la ve en su orden y puede abrir el vídeo por ahí

#### Scenario: Marca imposible
- **WHEN** escribe "12:75"
- **THEN** la app lo dice y no la guarda

### Requirement: Transcripciones
El usuario SHALL poder pegar una transcripción o elegir un fichero de texto, SRT o VTT. La app SHALL partirla en trozos
con su minuto, decir los huecos y MUST NOT inventar lo que falta. Un trozo elegido SHALL poder pasar a cita y propuesta
de tarjeta.

#### Scenario: SRT
- **WHEN** elige un fichero SRT
- **THEN** ve sus frases con el minuto de cada una

#### Scenario: Fichero demasiado grande
- **WHEN** el fichero supera el límite
- **THEN** la app lo dice y no guarda nada

### Requirement: Tarjetas que salen de una fuente
La app SHALL proponer tarjetas con las ideas, citas y marcas de la fuente, sin crear ninguna hasta que el usuario la
revise. Cada tarjeta creada SHALL conservar su fuente, con la página o el minuto.

#### Scenario: Aprobar
- **WHEN** revisa una propuesta que viene de la página 40 y la guarda
- **THEN** la tarjeta cita el libro y la página 40

#### Scenario: Volver a proponer
- **WHEN** añade una idea y vuelve a pedir propuestas
- **THEN** solo aparece la nueva y las descartadas siguen descartadas

### Requirement: Abrir fuera solo al pulsar
El enlace de una fuente SHALL abrirse en el navegador solo cuando el usuario lo pide, y solo si es http o https.

#### Scenario: Abrir
- **WHEN** pulsa abrir un artículo guardado
- **THEN** se abre en el navegador; antes de pulsar no hubo ninguna petición de red
