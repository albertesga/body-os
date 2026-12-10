# imported-vs-manual Specification

## Purpose

Mostrar los valores importados junto a las mediciones manuales con su origen, sin combinarlos ni declarar cuál es el correcto, y sin que alteren el dashboard ni los informes.

## Requirements

### Requirement: Comparación explícita
El sistema SHALL comparar valores importados con mediciones manuales de `body-mass`,
`resting-heart-rate` y `vo2max-wearable`, mostrando ambos valores, su diferencia y los días de
separación, cada uno rotulado con su origen. No SHALL calcular un valor combinado.

#### Scenario: Par del mismo día
- **WHEN** hay peso manual 80,2 kg y peso importado 80,6 kg el mismo día local
- **THEN** se muestra el par con diferencia +0,4 kg y origen de cada uno

#### Scenario: Sin dato en ±3 días
- **WHEN** el importado más cercano está a 5 días
- **THEN** no se emparejan y ambos aparecen por separado

### Requirement: Estimaciones de dispositivo
El VO2max importado SHALL rotularse "estimación de dispositivo" y SHALL no compararse con
`vo2max-lab`. La HRV SHALL mostrarse con su método y SHALL no compararse entre SDNN y RMSSD.

#### Scenario: VO2max de laboratorio
- **WHEN** se pide comparar VO2max importado
- **THEN** solo se ofrece contra `vo2max-wearable`

### Requirement: El resto de la app no cambia
Dashboard, informes y recomendaciones SHALL producir los mismos resultados con y sin datos
importados.

#### Scenario: Invarianza
- **WHEN** se importa un lote y se recalculan dashboard e informes
- **THEN** sus salidas son idénticas a las anteriores a la importación

### Requirement: Fases anteriores operativas
La actualización SHALL mantener operativas las fases 1–9.

#### Scenario: Humo
- **WHEN** se ejecuta la suite completa tras la migración
- **THEN** todos los tests previos siguen pasando
