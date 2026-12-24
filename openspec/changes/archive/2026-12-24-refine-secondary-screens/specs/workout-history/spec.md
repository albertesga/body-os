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
- **THEN** ve la ilustración, el nombre y "60 kg × 8, 7" en una línea, y el RIR de cada serie al desplegar "Todos los datos"

## ADDED Requirements

### Requirement: Dolor registrado, a la vista
Si un registro o su nota recogen dolor, su detalle MUST mostrar sin desplegar nada el consejo de
parar si aparece al entrenar y de consultar a un profesional si persiste.

#### Scenario: Entrenamiento con dolor
- **WHEN** el usuario abre una sesión con una serie con dolor 4/10
- **THEN** ve el consejo de parar y de consultar a un profesional si persiste, sin desplegar nada
