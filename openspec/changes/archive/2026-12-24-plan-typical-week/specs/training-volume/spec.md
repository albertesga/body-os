## MODIFIED Requirements

### Requirement: Volumen semanal planificado por músculo
La app SHALL calcular en Rust, por músculo y semana del calendario, las series **directas** (el músculo es
principal) y las **indirectas** (es secundario) de las sesiones con rutina programadas o completadas, con los
ejercicios de cada día si se cambiaron. Los estabilizadores MUST NOT contar. Si la semana no tiene sesiones, se
usa una semana tipo con cada rutina del patrón una vez. SHALL indicar que es volumen planificado, no realizado.

#### Scenario: Directas e indirectas
- **WHEN** la semana contiene 3 series de press de banca y nada más
- **THEN** el pectoral mayor tiene 3 directas y 0 indirectas, y el tríceps y el deltoides anterior 0 directas y 3 indirectas

#### Scenario: Estabilizador
- **WHEN** la semana contiene press de banca, donde los romboides son estabilizadores
- **THEN** los romboides tienen 0 directas y 0 indirectas

#### Scenario: Día cambiado
- **WHEN** una sesión de la semana se cambió para llevar solo dos de sus ejercicios
- **THEN** el volumen de esa semana cuenta esos dos y el de las demás semanas no cambia
