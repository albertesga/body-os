## ADDED Requirements

### Requirement: Alta de Comida
Sin Comida configurada, sus pantallas SHALL ofrecer un alta de tres preguntas: objetivo, qué no come y cómo
cocina (comidas al día, horas y tiempo). La edad, el sexo, la altura y el peso MUST salir del perfil, sin
volver a pedirlos. Hasta terminar el alta MUST NOT guardarse nada.

#### Scenario: Primera vez
- **WHEN** el usuario con perfil abre Recetas sin haber configurado Comida
- **THEN** ve el alta y no se le pregunta el peso

#### Scenario: Salir a medias
- **WHEN** cierra la app en la segunda pregunta
- **THEN** Comida sigue sin configurar y el resto de la app no cambia

#### Scenario: Menor de edad
- **WHEN** el perfil tiene 16 o 17 años
- **THEN** Comida explica que sus objetivos son solo para adultos, recomienda consultar a un profesional y no ofrece el alta

### Requirement: Objetivo diario visible y editable
El alta SHALL proponer energía y proteína al día con el método y los avisos de Food OS, y dejar cambiarlos
antes de guardar. El objetivo MUST NOT cambiar solo. Cada cambio SHALL guardarse como versión nueva, sin
alterar los días anteriores.

#### Scenario: Cambia el peso
- **WHEN** el usuario cambia su peso en Ajustes
- **THEN** el objetivo sigue igual y Nutrición ofrece recalcularlo, con el valor de antes y el nuevo

#### Scenario: Energía por debajo del mínimo de aviso
- **WHEN** el objetivo elegido activa un aviso del motor
- **THEN** el aviso se ve sin desplegar nada, antes de guardar

### Requirement: Traer los datos de Food OS
Si en el equipo hay datos de Food OS con el alta terminada y Comida está sin configurar, la app SHALL
ofrecer copiarlos como primera opción. La copia MUST abrir el original en solo lectura, comprobar que está
íntegro y dejar Comida igual que estaba si algo falla. MUST NOT ofrecerse si Comida ya tiene datos.

#### Scenario: Copia correcta
- **WHEN** el usuario pulsa "Traer mis datos de Food OS"
- **THEN** sus comidas planificadas, registros, objetivo y preferencias están en Plan OS y el fichero de Food OS no ha cambiado

#### Scenario: Datos dañados
- **WHEN** el fichero de Food OS no pasa la comprobación de integridad
- **THEN** la app lo dice, no copia nada y permite empezar de cero

#### Scenario: Versión más nueva
- **WHEN** los datos vienen de una versión de Food OS posterior a la que conoce la app
- **THEN** la copia se rechaza y se explica que hay que actualizar Plan OS

### Requirement: Comida no bloquea la app
La base de alimentos SHALL prepararse en segundo plano. Si se está preparando o no se puede abrir, las
pantallas de Comida MUST decirlo, y Cuerpo, Hoy y Semana MUST seguir funcionando.

#### Scenario: Primer arranque
- **WHEN** los alimentos todavía se están importando
- **THEN** Recetas dice que se está preparando y el usuario puede entrenar mientras tanto

#### Scenario: Base ilegible
- **WHEN** `food.sqlite3` no se puede abrir
- **THEN** Semana muestra las islas y un aviso de que faltan las comidas
