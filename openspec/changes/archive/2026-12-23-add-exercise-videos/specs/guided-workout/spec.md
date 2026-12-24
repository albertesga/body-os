## MODIFIED Requirements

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
