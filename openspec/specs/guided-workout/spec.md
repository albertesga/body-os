# guided-workout Specification

## Purpose

Entrenar un ejercicio cada vez a pantalla completa, con su demostración, los valores ya propuestos,
el descanso automático y un resumen final.

## Requirements

### Requirement: Sesión guiada ejercicio a ejercicio
Al empezar un entrenamiento, la app SHALL mostrar a pantalla completa un solo ejercicio con su
demostración, el número de serie, el objetivo, los valores de carga y repeticiones (o segundos)
ya rellenados y la acción "Serie hecha". Los valores iniciales MUST salir, por este orden, del
objetivo aceptado, de la serie anterior de la sesión, de la última vez o del mínimo del rango.
Lo que el usuario escriba MUST guardarse como en la lista (ver `workout-logging`), también al
salir o cambiar de vista.

#### Scenario: Completar una serie
- **WHEN** el usuario pulsa "Serie hecha" con 100 kg y 5 repeticiones
- **THEN** la serie queda guardada con esos valores y empieza el descanso planificado

#### Scenario: Sin historial de carga
- **WHEN** el ejercicio usa carga externa y no hay registros
- **THEN** la carga aparece vacía, se pide elegirla y no se inventa un valor

#### Scenario: Salir con un valor recién escrito
- **WHEN** el usuario escribe 62,5 kg y sale antes de completar la serie
- **THEN** al volver, la serie sigue pendiente con 62,5 kg

#### Scenario: Reabrir la app
- **WHEN** se cierra la app en la serie 2 del tercer ejercicio y se vuelve a abrir
- **THEN** la sesión continúa en esa serie

### Requirement: Esfuerzo opcional en lenguaje llano
En los ejercicios por repeticiones, la sesión guiada SHALL preguntar "¿Cuántas más podrías haber
hecho?" con 0, 1, 2, 3 y 4 o más, y guardarlo como RIR. MUST poder completarse la serie sin contestar.

#### Scenario: Sin respuesta
- **WHEN** el usuario completa la serie sin elegir
- **THEN** la serie se guarda sin RIR

### Requirement: Salidas de la sesión guiada
En cada ejercicio la app SHALL ofrecer "Cómo se hace", "Cambiar ejercicio", "Me duele", saltar y
ver la lista completa. Lo escrito MUST guardarse antes de cambiar de vista. "Me duele" MUST
registrar el dolor en la serie, mostrar el aviso de salud existente y ofrecer omitir el
ejercicio. El dolor apuntado MUST conservarse al cerrar la sesión y MUST impedir que se proponga
subir la carga o las repeticiones.

#### Scenario: Me duele
- **WHEN** el usuario pulsa "Me duele"
- **THEN** ve la recomendación de parar y consultar a un profesional, y puede omitir el ejercicio

#### Scenario: Dolor en una serie que no se termina
- **WHEN** el usuario completa una serie, apunta dolor 7 en la siguiente y salta el ejercicio
- **THEN** el resumen no propone subir, muestra el aviso de salud y el registro guarda ese dolor en la última serie hecha

#### Scenario: Ver lista
- **WHEN** el usuario abre la lista
- **THEN** ve la vista completa actual, con reordenar, notas y edición de series, y puede volver
- **AND** los valores que acaba de escribir en la serie aparecen en la lista

#### Scenario: Cambiar de ejercicio con algo escrito
- **WHEN** el usuario cambia el peso de la serie, salta a otro ejercicio y vuelve
- **THEN** la serie conserva el peso que escribió

#### Scenario: Dolor sin ninguna serie hecha
- **WHEN** el usuario apunta dolor 4 en la primera serie, salta el ejercicio y cierra la sesión
- **THEN** la nota del registro termina con "Dolor 4/10 en" y el nombre del ejercicio

### Requirement: Final de sesión
Al completar la última serie, la app SHALL mostrar un resumen con la barra cargada, un disco por
ejercicio hecho, las series, la duración y las mejores marcas de esa sesión calculadas en Rust, y
ofrecer las decisiones de progresión. Una marca sin carga externa MUST expresarse en repeticiones o
tiempo, no como "0 kg". Una marca estimada sin RIR MUST decirlo. Si la sesión estuvo abierta más de
6 h (criterio de producto), el resumen no muestra la duración: no dice cuánto se entrenó.

#### Scenario: Ninguna serie hecha
- **WHEN** el usuario salta todos los ejercicios
- **THEN** la app no da la sesión por hecha y ofrece volver a la lista o salir dejándola pendiente

#### Scenario: Sesión terminada
- **WHEN** el usuario completa la última serie y confirma
- **THEN** la sesión se cierra, aparece el resumen y Hoy la marca como hecha

#### Scenario: Dominadas sin lastre
- **WHEN** el usuario hace dominadas sin lastre de 6 y 7 repeticiones
- **THEN** el resumen y el objetivo de la próxima vez hablan de repeticiones, sin "0 kg"

#### Scenario: Sesión olvidada abierta
- **WHEN** el usuario termina a las 20:00 una sesión que empezó a las 8:00
- **THEN** el resumen muestra las series sin duración
