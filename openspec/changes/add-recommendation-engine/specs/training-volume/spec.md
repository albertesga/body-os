## ADDED Requirements

### Requirement: Objetivo semanal por grupo muscular
El usuario SHALL poder fijar, por grupo muscular, un objetivo opcional de series directas
semanales (1–40) o quitarlo. Rust MUST validar el grupo contra el vocabulario y el rango. El
objetivo solo sirve de referencia para las recomendaciones y MUST NOT cambiar el plan ni
marcar error en el panel de volumen.

#### Scenario: Fijar objetivo
- **WHEN** el usuario fija 10 series directas semanales para espalda
- **THEN** se guarda y la regla de volumen lo usa como referencia de espalda

#### Scenario: Grupo desconocido
- **WHEN** se envía un objetivo para el grupo `tail`
- **THEN** el comando devuelve un error de validación
