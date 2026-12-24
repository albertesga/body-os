## MODIFIED Requirements

### Requirement: Clips locales en bucle
Los ejercicios con clip empaquetado SHALL mostrarlo en bucle y sin sonido en Hoy, la sesión y la
ficha, en lugar de la ilustración animada. MUST funcionar sin conexión y MUST poder pararse. El clip MUST verse entero,
sin recortar a la persona ni el rótulo con el nombre.

#### Scenario: Sin conexión
- **WHEN** el usuario abre la sentadilla trasera sin conexión
- **THEN** ve el clip en movimiento

#### Scenario: Movimiento reducido
- **WHEN** el sistema pide reducir el movimiento
- **THEN** el clip aparece parado, con un botón para reproducirlo

#### Scenario: Hoy
- **WHEN** algún ejercicio de la sesión de hoy tiene clip
- **THEN** la imagen grande de Hoy es ese clip

#### Scenario: Clip que no se puede reproducir
- **WHEN** el clip falla al cargar
- **THEN** se ve la ilustración del ejercicio

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho y Hoy enseña el clip de press militar
- **THEN** se ve el fotograma completo con el rótulo "Press militar", sobre el color de la zona
