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
