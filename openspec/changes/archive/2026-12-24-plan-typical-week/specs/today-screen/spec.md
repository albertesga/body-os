## ADDED Requirements

### Requirement: Hoy sigue lo que haya cambiado en el día
Si los ejercicios de la sesión de hoy se cambiaron solo para ese día, Hoy SHALL mostrar esos ejercicios y su
duración estimada. Con rutinas creadas, un día sin sesión pero con otra actividad SHALL nombrarla y mostrar su dibujo si lo tiene.

#### Scenario: Sesión cambiada
- **WHEN** la sesión de hoy se cambió para llevar solo dos ejercicios
- **THEN** Hoy muestra "2 ejercicios" y esos dos dibujos

#### Scenario: Día de pádel
- **WHEN** hoy hay pádel y ninguna sesión
- **THEN** Hoy se titula "Hoy, Pádel", con su dibujo, y dice cuál es la próxima sesión
