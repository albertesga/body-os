## ADDED Requirements

### Requirement: Sesión guiada ejercicio a ejercicio
Al empezar un entrenamiento, la app SHALL mostrar a pantalla completa un solo ejercicio con su
demostración, el número de serie, el objetivo, los valores de carga y repeticiones (o segundos)
ya rellenados y la acción "Serie hecha". Los valores iniciales MUST salir, por este orden, del
objetivo aceptado, de la serie anterior de la sesión, de la última vez o del mínimo del rango.

#### Scenario: Completar una serie
- **WHEN** el usuario pulsa "Serie hecha" con 100 kg y 5 repeticiones
- **THEN** la serie queda guardada con esos valores y empieza el descanso planificado

#### Scenario: Sin historial de carga
- **WHEN** el ejercicio usa carga externa y no hay registros
- **THEN** la carga aparece vacía, se pide elegirla y no se inventa un valor

#### Scenario: Reabrir la app
- **WHEN** se cierra la app en la serie 2 del tercer ejercicio y se vuelve a abrir
- **THEN** la sesión continúa en esa serie

### Requirement: Esfuerzo opcional en lenguaje llano
La sesión guiada SHALL preguntar "¿Cuántas más podrías haber hecho?" con 0, 1, 2, 3 y 4 o más,
y guardarlo como RIR. MUST poder completarse la serie sin contestar.

#### Scenario: Sin respuesta
- **WHEN** el usuario completa la serie sin elegir
- **THEN** la serie se guarda sin RIR

### Requirement: Salidas de la sesión guiada
En cada ejercicio la app SHALL ofrecer "Cómo se hace", "Cambiar ejercicio", "Me duele",
saltar y ver la lista completa. "Me duele" MUST registrar el dolor en la serie, mostrar el
aviso de salud existente y ofrecer omitir el ejercicio.

#### Scenario: Me duele
- **WHEN** el usuario pulsa "Me duele"
- **THEN** ve la recomendación de parar y consultar a un profesional, y puede omitir el ejercicio

#### Scenario: Ver lista
- **WHEN** el usuario abre la lista
- **THEN** ve la vista completa actual, con reordenar, notas y edición de series, y puede volver

### Requirement: Final de sesión
Al completar la última serie, la app SHALL mostrar un resumen con series hechas, duración y
mejores marcas de esa sesión calculadas en Rust, y ofrecer las decisiones de progresión.

#### Scenario: Sesión terminada
- **WHEN** el usuario completa la última serie y confirma
- **THEN** la sesión se cierra, aparece el resumen y Hoy la marca como hecha
