# training-volume Specification

## Purpose

Calcular y mostrar el volumen semanal planificado por músculo y grupo, separando estímulo
directo e indirecto, sin imponer el mismo volumen a todos los músculos.

## Requirements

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

### Requirement: Estimación ponderada configurable
La app SHALL ofrecer una estimación ponderada = directas + factor × indirectas, con factor
configurable entre 0 y 1 (0,5 por defecto) y guardado en ajustes. Directas e indirectas MUST
mostrarse siempre por separado y la estimación MUST etiquetarse como "estimación ponderada,
convención del producto, no equivalencia fisiológica".

#### Scenario: Cambiar el factor
- **WHEN** el tríceps tiene 6 directas y 4 indirectas y el usuario pone el factor en 0,25
- **THEN** la estimación ponderada del tríceps es 7 y las cifras 6 y 4 siguen visibles

### Requirement: Volumen por grupo y referencia sin imposición
La app SHALL agregar el volumen por grupo muscular (vocabulario de `muscles.md`). Con
objetivo de hipertrofia SHALL mostrar ~10 series semanales por grupo como referencia
dosis-respuesta (ACSM 2026) sin marcar como error estar por debajo ni exigir el mismo
volumen en todos los grupos.

#### Scenario: Grupo por debajo de la referencia
- **WHEN** el objetivo es hipertrofia y los gemelos suman 4 series directas
- **THEN** se muestra "4 directas · referencia ~10/sem (ACSM 2026)" sin estado de error

### Requirement: Músculos incluidos y no incluidos
La app SHALL listar qué músculos tiene el programa de la semana como directos, cuáles solo
como indirectos y cuáles no incluidos, y SHALL poder verlo en el mapa corporal.

#### Scenario: Músculo no incluido
- **WHEN** ningún ejercicio de la semana trabaja el tibial anterior como principal o secundario
- **THEN** el tibial anterior aparece en "no incluidos"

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

### Requirement: Movilidad y pliometría fuera del volumen
El volumen semanal, planificado y hecho, MUST NOT contar las series de ejercicios de tipo `mobility` o
`plyometric`: no son series de fuerza. El volumen planificado y los informes nuevos SHALL declarar
`metric_version` 2; los informes ya guardados no cambian.

#### Scenario: Rutina con estiramientos
- **WHEN** una rutina tiene 3 series de sentadilla y 2 de estiramiento de cuádriceps
- **THEN** el cuádriceps suma 3 series directas

#### Scenario: Saltos registrados
- **WHEN** el usuario completa 3 series de salto al cajón
- **THEN** el volumen hecho de cuádriceps no cambia
