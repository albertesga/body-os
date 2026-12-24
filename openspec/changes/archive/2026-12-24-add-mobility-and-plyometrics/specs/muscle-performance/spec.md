## MODIFIED Requirements

### Requirement: Estado de actividad por músculo
Para cada región del mapa y el periodo elegido, la app SHALL calcular en Rust un estado de
actividad: "evaluado" (resultado válido de una métrica ligada a un ejercicio cuyo músculo
principal es el de la región), si no "entrenado" (al menos una serie completada no de
calentamiento de un ejercicio de fuerza con ese músculo como principal; la movilidad y la
pliometría no cuentan), si no "seleccionado, no entrenado" (región en la selección muscular), si
no "sin seleccionar".

#### Scenario: Entrenado sin evaluar
- **WHEN** el usuario completó press de banca la semana pasada y no tiene evaluaciones
- **THEN** el pectoral mayor aparece "entrenado" y el tríceps, secundario en ese ejercicio, no cambia por ello

#### Scenario: Evaluado
- **WHEN** hay un resultado de dominadas máximas en el periodo
- **THEN** el dorsal ancho aparece "evaluado"

#### Scenario: Solo saltos
- **WHEN** el usuario solo ha completado saltos al cajón en el periodo
- **THEN** el cuádriceps no aparece "entrenado"
