# learn-session Specification

## Purpose

Estudiar en sesiones guiadas cortas que presentan, preguntan y repiten lo justo, con una corrección que el usuario
puede cambiar y sin perder ninguna respuesta.

## Requirements

### Requirement: Sesión con un botón
El usuario SHALL poder empezar a estudiar con una pulsación desde Hoy, Camino o Semana, con el dominio y la duración
ya propuestos (5, 12 o 20 minutos, la más cercana a su tiempo diario) y la posibilidad de cambiarlos antes. La sesión
SHALL componerse en Rust y ser igual para los mismos datos y semilla, con los repasos vencidos y las tarjetas
nuevas que permitan los límites diarios.

#### Scenario: Empezar
- **WHEN** pulsa "Empezar sesión"
- **THEN** ve el primer paso sin formularios intermedios

#### Scenario: Mucho atraso
- **WHEN** los repasos vencidos superan el máximo diario
- **THEN** la sesión no lleva tarjetas nuevas y lo dice en una línea

#### Scenario: Nada que practicar
- **WHEN** no quedan repasos, tarjetas nuevas ni nada estudiado en el dominio
- **THEN** se explica y no se puede empezar una sesión vacía

### Requirement: Cuatro pasos
La sesión SHALL recorrer Conoce, Reconoce, Recuerda y Usa, omitiendo los que no tengan material. La respuesta MUST
estar oculta hasta que el usuario lo intente o diga que no lo sabe. Una tarjeta SHALL preguntarse como máximo dos
veces puntuadas y lo fallado SHALL volver una vez al final como práctica;
en Emparejar, la pareja fallada se reintenta en el momento.

#### Scenario: Solo repasos
- **WHEN** no quedan tarjetas nuevas
- **THEN** la sesión empieza en Recuerda y termina en Usa

#### Scenario: Fallo
- **WHEN** falla una pregunta
- **THEN** ve la respuesta correcta y la pregunta reaparece una vez antes de terminar, sin contar como repaso

### Requirement: Corregir con criterio
Las respuestas escritas SHALL corregirse en Rust, sin distinguir mayúsculas ni tildes y admitiendo una errata leve.
El usuario SHALL poder cambiar el veredicto en los dos sentidos. Lo que no se puede corregir solo SHALL valorarlo el
usuario comparando con la respuesta. MUST NOT haber notas ni niveles.

#### Scenario: Errata leve
- **WHEN** la respuesta es "to get along with" y escribe "get alnog with"
- **THEN** cuenta como acierto, ve la forma correcta y puede decir "No era eso"

#### Scenario: Sinónimo válido
- **WHEN** escribe un significado correcto que la tarjeta no recoge y pulsa "Mi respuesta era válida"
- **THEN** se registra como acierto

### Requirement: Nada se pierde
Cada respuesta SHALL guardarse al darla en un historial que no se reescribe: una corrección añade una entrada. Si
guardar falla, la app SHALL decirlo y poder reintentarlo. Salir a mitad MUST conservar lo respondido y su tiempo.

#### Scenario: Salir a mitad
- **WHEN** responde 5 de 12 preguntas y sale
- **THEN** los 5 repasos y el tiempo quedan guardados y puede empezar otra sesión

#### Scenario: Cierre inesperado
- **WHEN** la app se cerró con una sesión en marcha
- **THEN** al abrirla se cierra con el tiempo hasta la última respuesta y no impide empezar otra

### Requirement: Resumen honesto
Al terminar SHALL decir cuánto se recordó sin mirar, qué tarjetas empezaron y cuándo vuelve la primera. MUST NOT
mostrar rachas, puntos ni una nota global.

#### Scenario: Fin de sesión
- **WHEN** acierta 4 de 6
- **THEN** ve "Has recordado 4 de 6 sin mirar", el próximo repaso y "Otra sesión corta"

### Requirement: Sesión con teclado y con voz local
La sesión SHALL poder completarse solo con teclado y anunciar los resultados a lectores de pantalla. El audio SHALL
usar solo voces instaladas en el equipo que funcionen sin red; sin ellas, la sesión MUST elegir otros ejercicios.

#### Scenario: Solo teclado
- **WHEN** pulsa 2 y después Intro en una pregunta de opciones
- **THEN** elige y comprueba la segunda, y el foco pasa a "Seguir"

#### Scenario: Sin voz inglesa
- **WHEN** el sistema no tiene una voz inglesa local
- **THEN** no aparecen Dictado ni Escucha y elige, y Practicar explica cómo añadirla
