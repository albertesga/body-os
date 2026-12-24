# learn-setup Specification

## Purpose

Preparar Aprender en una página o con una copia de los datos de Learn OS, y cambiar después esas respuestas.

## Requirements

### Requirement: Alta de Aprender
Sin configurar, el grupo Aprender SHALL mostrar un alta de cuatro preguntas: qué quiere aprender, por orden de
preferencia; su nivel de Inglés, si lo elige; cuántos minutos al día; y qué días estudia. Al terminar SHALL
ofrecer la primera sesión. MUST NOT volver a pedir nombre ni idioma. El resto del perfil SHALL tomar valores por
defecto editables en Ajustes.

#### Scenario: Primera vez
- **WHEN** el usuario elige Inglés e Historia, B1, 15 minutos y de lunes a viernes
- **THEN** el perfil queda guardado con el tiempo semanal repartido entre los dos y se ofrece empezar una sesión

#### Scenario: Sin elegir nada
- **WHEN** intenta seguir sin elegir ningún dominio
- **THEN** no avanza y se dice qué falta

### Requirement: Perfil de estudio editable
Ajustes SHALL tener una sección Aprender con dominios y su orden, nivel de Inglés, minutos y días de estudio,
y los límites diarios de repasos y preguntas nuevas. El usuario SHALL poder crear dominios propios. Cambiar el
perfil MUST NOT tocar tarjetas ni historial.

#### Scenario: Dominio propio
- **WHEN** crea el dominio "Filosofía"
- **THEN** aparece en Camino, Practicar y Biblioteca con su color y su nombre

### Requirement: Traer los datos de Learn OS
Si en el equipo hay datos de Learn OS con el alta terminada y Aprender está sin configurar, la app SHALL
ofrecer copiarlos como primera opción. La copia MUST abrir el original en solo lectura, comprobar que está
íntegro y dejar Aprender igual que estaba si algo falla. MUST NOT ofrecerse si Aprender ya tiene datos. Lo que
la app todavía no enseñe MUST conservarse en la copia.

#### Scenario: Copia correcta
- **WHEN** pulsa "Traer mis datos de Learn OS"
- **THEN** sus tarjetas, repasos, fechas de repaso y perfil están en Plan OS y el fichero de Learn OS no ha cambiado

#### Scenario: Datos dañados
- **WHEN** el fichero no pasa la comprobación de integridad o no tiene las tablas de Learn OS
- **THEN** la app lo dice, no copia nada y permite empezar de cero

#### Scenario: Versión más nueva
- **WHEN** los datos vienen de una versión de Learn OS posterior a la que conoce la app
- **THEN** la copia se rechaza y se explica que hay que actualizar Plan OS

### Requirement: Aprender no bloquea la app
Si los datos de Aprender no se pueden abrir, sus pantallas MUST decirlo, y Cuerpo, Comida, Hoy y Semana MUST
seguir funcionando.

#### Scenario: Base ilegible
- **WHEN** `learn.sqlite3` no se puede abrir
- **THEN** Hoy y Semana muestran lo demás con un aviso de que falta el estudio
