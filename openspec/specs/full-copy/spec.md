# full-copy Specification

## Purpose

Guardar en un solo fichero todos los datos de Plan OS, volver a ellos sin perder lo que había y tener siempre una copia antes de actualizar.

## Requirements

### Requirement: Guardar una copia de todo
El usuario SHALL poder guardar en un fichero todos los datos de Plan OS: Cuerpo, Semana, Comida, Aprender y las fotos y
vídeos de sus intentos. SHALL ver cuánto ocupan las fotos y los vídeos y poder dejarlos fuera. SHALL saber que el fichero no
va cifrado y lleva datos de salud. El sitio lo MUST elegir en el diálogo del sistema, y la pantalla MUST NOT recibir la ruta.

#### Scenario: Copia completa
- **WHEN** guarda una copia y la restaura en una instalación vacía
- **THEN** están sus entrenos, objetivos, marcas, islas, comidas, recetas propias, tarjetas y repasos

#### Scenario: Sin vídeos
- **WHEN** deja fuera las fotos y los vídeos
- **THEN** la copia no los lleva y al restaurarla los intentos conservan todo lo demás

#### Scenario: Cancelar el diálogo
- **WHEN** cierra el diálogo sin elegir
- **THEN** no se escribe ningún fichero

#### Scenario: Un módulo que no se abre
- **WHEN** la base de Comida está dañada y guarda una copia
- **THEN** la copia lleva lo demás y la app dice que Comida no va dentro

### Requirement: Restaurar una copia
SHALL poder volver a una copia. Antes SHALL comprobarla entera, enseñar su fecha y lo que trae, y pedir una palabra escrita.
SHALL guardar una copia de lo que había. MUST NOT cambiar nada si alguna parte no vale o si algo falla a mitad.

#### Scenario: Ida y vuelta
- **WHEN** guarda una copia, borra un entreno y cambia una tarjeta, y restaura
- **THEN** las dos cosas vuelven a como estaban

#### Scenario: Una parte dañada
- **WHEN** la parte de Aprender del fichero está dañada
- **THEN** la app dice por qué no sirve y ni Cuerpo ni Comida cambian

#### Scenario: Fichero ajeno
- **WHEN** elige un ZIP que no ha hecho Plan OS, o uno con vistas o disparadores ajenos, o con otras tablas en la parte de Cuerpo
- **THEN** la app no lo acepta y nada cambia

#### Scenario: Versión posterior
- **WHEN** la copia es de una versión más nueva
- **THEN** la app pide actualizar y nada cambia

#### Scenario: Sin la palabra
- **WHEN** no escribe la palabra pedida
- **THEN** no se restaura, aunque se llame al comando directamente

#### Scenario: Algo cambia mientras tanto
- **WHEN** se guarda algo después de la copia previa y antes de cambiar las bases
- **THEN** no se restaura, lo guardado sigue ahí y la app pide repetirlo

#### Scenario: Ordenador nuevo
- **WHEN** abre la app sin configurar y dice que tiene una copia
- **THEN** la restaura sin pasar por la configuración inicial y la app abre con sus datos

#### Scenario: Entrenamiento a medias
- **WHEN** hay un entrenamiento abierto
- **THEN** la app pide terminarlo o descartarlo antes de restaurar

### Requirement: Copia antes de actualizar los datos
Cuando una versión nueva necesita cambiar una base, la app SHALL guardar antes una copia de las tres en su carpeta de datos y
conservar las 3 últimas. Si no puede guardarla MUST NOT cambiar la base, y lo SHALL explicar.

#### Scenario: Actualización
- **WHEN** abre la app con una base de una versión anterior
- **THEN** hay una copia de las tres bases tal como estaban y la app sigue con los datos de siempre

#### Scenario: Sin espacio
- **WHEN** no se puede escribir la copia
- **THEN** la base queda como estaba y la app dice que falta sitio en el disco

#### Scenario: Base antigua dañada
- **WHEN** abre la app varias veces con una base de una versión anterior que no se puede leer entera
- **THEN** las copias que ya había siguen ahí

#### Scenario: Ver las copias
- **WHEN** abre las copias en Ajustes
- **THEN** ve las que ha guardado la app sola, con su fecha, el motivo y su tamaño, y puede volver a una de ellas

### Requirement: Borrar una copia de la app
El usuario SHALL poder borrar cada copia que ha guardado la app sola, después de confirmarlo. Al borrar los datos de Comida o
de Aprender sin copia, la app SHALL decir que las copias de todo Plan OS los conservan y dónde se borran.

#### Scenario: Borrar una
- **WHEN** pulsa Borrar en una copia y lo confirma
- **THEN** esa copia desaparece de la carpeta y de la lista, y las demás siguen

### Requirement: Recuperar cuando la app no abre
Si la base de Cuerpo no se puede abrir, la pantalla de error SHALL ofrecer restaurar una copia. La base que no se abre se
MUST apartar sin borrarla.

#### Scenario: Base dañada
- **WHEN** la base de Cuerpo está dañada y el usuario elige una copia y escribe la palabra
- **THEN** la app vuelve a abrirse con los datos de la copia y el fichero dañado sigue en su carpeta con otro nombre

#### Scenario: Base de una versión posterior
- **WHEN** la base es de una versión más nueva de la app
- **THEN** la pantalla explica que hay que actualizar y no ofrece cambiar los datos
