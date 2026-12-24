## ADDED Requirements

### Requirement: Clips propios de pliometría
Todos los ejercicios de tipo `plyometric` SHALL tener un clip local animado por el proyecto que recorra el
movimiento completo y escriba en español el nombre de cada fase. Cada clip MUST llevar a "Body OS" como
autor, ocupar 300 KB o menos y poder regenerarse con un script del repositorio.

#### Scenario: Salto vertical
- **WHEN** el usuario abre "Salto vertical" sin conexión
- **THEN** ve el salto en bucle con sus fases, de la preparación a la caída

#### Scenario: Pliometría sin clip
- **WHEN** un ejercicio de pliometría del catálogo no tiene clip
- **THEN** el test del catálogo falla
