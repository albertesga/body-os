## MODIFIED Requirements

### Requirement: Estados honestos
Un adapter SHALL estar `available` solo si funciona hoy. Los de API (Garmin, Polar, Withings,
Whoop, Oura, Strava, Google Health) y HealthKit directo SHALL figurar como `not_available` con
el motivo, sin código de conexión ficticio. La importación de la exportación de Apple Health
(`export.zip`/`export.xml`) SHALL figurar como `available` con método `file`.

#### Scenario: HealthKit en Mac
- **WHEN** se lista Apple Health
- **THEN** la conexión directa (HealthKit) figura `not_available` con el motivo de que no está accesible en macOS, y la importación del archivo exportado figura `available` con método `file`
