## MODIFIED Requirements

### Requirement: Consulta del historial
La app SHALL listar todos los registros del más reciente al más antiguo como tarjetas ilustradas,
con paginación y con filtros por fechas y ejercicio plegados, y mostrar en cada uno fecha,
nombre, duración, estado, series completadas y ejercicios. El detalle SHALL resumir las series de
cada ejercicio con sus valores en la unidad elegida, y ofrecer todos los datos de cada serie
plegados.

#### Scenario: Filtrar por ejercicio
- **WHEN** el usuario filtra el historial por press de banca
- **THEN** ve solo los registros que contienen series completadas de press de banca, más recientes primero

#### Scenario: Leer un entrenamiento
- **WHEN** el usuario abre una sesión con press de banca a 60 kg de 8 y 7 repeticiones
- **THEN** ve la ilustración, el nombre y "60 kg × 8, 60 kg × 7" en una línea, y el RIR de cada serie al desplegar "Todos los datos"
