## ADDED Requirements

### Requirement: Alta ilustrada por preguntas
Cada paso del onboarding SHALL ocupar toda la pantalla con una imagen o vídeo de la app, una
pregunta como título, el progreso del asistente y sus opciones. Objetivos y material SHALL
elegirse en tarjetas ilustradas. Los datos opcionales (cintura y sexo) y la duración máxima SHALL
estar plegados, y un error en ellos MUST desplegarlos. Si la biblioteca no se puede leer, el
onboarding MUST poder completarse sin imágenes.

#### Scenario: Elegir objetivo con imagen
- **WHEN** el usuario llega al paso de objetivos
- **THEN** ve cada objetivo como una tarjeta con ilustración y nombre, y al pulsarla queda marcada

#### Scenario: Error en un dato plegado
- **WHEN** el usuario escribe 5 cm de cintura, pliega esos datos y pulsa "Siguiente"
- **THEN** los datos opcionales se despliegan con el error junto al campo

#### Scenario: Sin imágenes
- **WHEN** la biblioteca de ejercicios no se puede leer
- **THEN** el asistente muestra las opciones con su nombre y se puede terminar

#### Scenario: Duración con un botón
- **WHEN** el usuario elige 45 min
- **THEN** la duración preferida queda en 45 minutos y la máxima conserva su valor

#### Scenario: Duración mayor que la máxima
- **WHEN** la máxima es 60 minutos y el usuario elige el botón de 75 min
- **THEN** la máxima pasa a 75 minutos y el paso sigue siendo válido
