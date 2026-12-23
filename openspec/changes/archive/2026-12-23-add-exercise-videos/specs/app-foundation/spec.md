## MODIFIED Requirements

### Requirement: Datos solo en local
La app SHALL funcionar sin conexión de red y MUST NOT enviar datos del usuario fuera del equipo.
La única conexión que la app puede iniciar es la del reproductor de tutoriales (requisito
"Excepción única para tutoriales").

#### Scenario: Sin red
- **WHEN** el equipo no tiene conexión
- **THEN** el onboarding, el mapa y Ajustes funcionan igual

#### Scenario: Contenido remoto bloqueado
- **WHEN** la interfaz intenta cargar un recurso o navegar a un origen remoto
- **THEN** la política de seguridad de contenido lo bloquea

## ADDED Requirements

### Requirement: Excepción única para tutoriales
La única conexión a internet que la app SHALL permitir es el reproductor de tutoriales, iniciada
por el usuario y dentro de un marco aislado sin acceso a comandos ni a datos de la app. Cualquier
otro contenido remoto MUST seguir bloqueado.

#### Scenario: Otro origen
- **WHEN** la interfaz intenta cargar una imagen, un script o un marco remoto directamente
- **THEN** la política de seguridad de contenido lo bloquea

#### Scenario: Marco sin comandos
- **WHEN** el marco del tutorial intenta llamar a un comando de la app
- **THEN** no tiene acceso

#### Scenario: Permisos del sistema
- **WHEN** el marco del tutorial pide la cámara, el micrófono o la ubicación
- **THEN** la app lo deniega sin preguntar al usuario
