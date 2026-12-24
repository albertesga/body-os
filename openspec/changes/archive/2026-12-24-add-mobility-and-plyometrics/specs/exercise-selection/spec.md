## MODIFIED Requirements

### Requirement: Cobertura muscular
La app SHALL calcular para cada músculo un nivel de cobertura a partir de la selección
actual: "cubierto" si algún ejercicio de fuerza seleccionado lo tiene como principal, "solo
secundario" si solo participa como secundario en ejercicios seleccionados, y "sin cubrir" en
otro caso. Los estabilizadores, la movilidad y la pliometría MUST NOT contar para la cobertura. El cálculo MUST hacerse en
Rust y no expresarse como volumen ni porcentaje.

#### Scenario: Cubierto por otro músculo
- **WHEN** el único ejercicio seleccionado es el press de banca para el pectoral mayor
- **THEN** el pectoral mayor está cubierto y el tríceps braquial y el deltoides anterior están como solo secundario

#### Scenario: Sin cubrir
- **WHEN** ningún ejercicio seleccionado trabaja los gemelos como principal o secundario
- **THEN** el gastrocnemio aparece como sin cubrir

#### Scenario: Solo un estiramiento
- **WHEN** el usuario elige para los isquiotibiales solo un estiramiento
- **THEN** los isquiotibiales siguen sin cubrir
