# assistant-interface Specification

## Purpose

Dejar un contrato para un futuro asistente que solo explique recomendaciones ya calculadas en la app, sin red ni implementación remota en este momento.

## Requirements

### Requirement: Contrato para un asistente futuro
El dominio SHALL definir un contrato (trait y tipos) para un asistente que explique
recomendaciones ya calculadas, con una implementación por defecto sin conexión que responde
"no disponible". Este change MUST NOT añadir implementaciones remotas, llamadas de red,
comandos IPC del asistente ni dependencias nuevas.

#### Scenario: Asistente por defecto
- **WHEN** se pide una explicación al asistente por defecto
- **THEN** devuelve el error "no disponible" y las recomendaciones siguen funcionando igual

### Requirement: Límites del asistente
El contrato SHALL permitir solo explicar: la petición contiene las recomendaciones y una
pregunta opcional, sin perfil ni datos fuera de su evidencia, y la respuesta solo texto y las
claves citadas. Un asistente MUST NOT crear, borrar, reordenar ni cambiar recomendaciones,
umbrales, decisiones ni el plan; el motor determinista sigue siendo la fuente de verdad. Una
implementación remota futura MUST requerir decisión explícita y consentimiento del usuario.

#### Scenario: Respuesta con claves desconocidas
- **WHEN** una respuesta de asistente cita una clave que no está en la petición
- **THEN** la validación del contrato la rechaza
