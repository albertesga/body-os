# app-foundation Specification

## Purpose

Base técnica de la app de escritorio Body OS: almacenamiento local de los datos del usuario
con migraciones versionadas, frontera IPC tipada entre la interfaz y el núcleo, y
configuración de seguridad de mínimo privilegio.

## Requirements

### Requirement: Almacenamiento local con migraciones versionadas
La app SHALL guardar los datos del usuario en una base SQLite dentro del directorio de
datos de la aplicación del sistema operativo y SHALL aplicar al arrancar, en orden y una
sola vez, las migraciones pendientes.

#### Scenario: Primer arranque
- **WHEN** la app arranca y no existe base de datos
- **THEN** se crea la base de datos en el directorio de datos de la app con todas las migraciones aplicadas

#### Scenario: Arranque con base existente
- **WHEN** la app arranca con una base de datos ya migrada
- **THEN** no se reaplica ninguna migración y los datos existentes se conservan

#### Scenario: Base de datos de una versión futura
- **WHEN** la base de datos tiene una versión de esquema mayor que la que conoce la app
- **THEN** la app no modifica la base y muestra un error comprensible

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

### Requirement: Frontera IPC tipada y validada
La interfaz SHALL acceder a los datos solo mediante comandos tipados, uno por caso de uso.
Cada comando MUST validar sus entradas en el núcleo y devolver errores tipados sin detalles internos.

#### Scenario: Entrada inválida desde la interfaz
- **WHEN** la interfaz envía a un comando un valor fuera de rango
- **THEN** el comando devuelve un error de validación con el campo afectado y no guarda nada

#### Scenario: Error interno
- **WHEN** falla la base de datos durante un comando
- **THEN** la interfaz recibe un error genérico sin rutas, SQL ni trazas

### Requirement: Permisos mínimos de la ventana
La ventana principal SHALL tener solo los permisos que usa y SHALL exponer únicamente los
comandos de esta funcionalidad.

#### Scenario: Comando no declarado
- **WHEN** la interfaz invoca un comando que no está en la lista permitida
- **THEN** la invocación se rechaza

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
