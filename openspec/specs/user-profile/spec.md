# user-profile Specification

## Purpose

Captura y edición del perfil del usuario (datos personales, experiencia, equipamiento,
objetivos y disponibilidad) que el resto de Body OS usará para personalizar el entrenamiento.

## Requirements

### Requirement: Onboarding obligatorio en el primer uso
Mientras no exista un perfil completo, la app SHALL mostrar un asistente de cuatro pasos en
este orden: perfil personal, equipamiento, objetivos y disponibilidad.

#### Scenario: Primer arranque
- **WHEN** el usuario abre la app sin perfil guardado
- **THEN** ve el primer paso del onboarding y no el resto de la app

#### Scenario: Navegación entre pasos
- **WHEN** el usuario vuelve a un paso anterior
- **THEN** los valores ya introducidos se conservan

#### Scenario: Perfil completo
- **WHEN** el usuario abre la app con el onboarding completado
- **THEN** ve directamente Hoy

### Requirement: Datos del perfil personal
El paso de perfil SHALL pedir nombre (obligatorio), edad, sexo (opcional), altura, peso,
perímetro de cintura (opcional) y experiencia entrenando. Altura, peso y cintura MUST
guardarse en unidades SI aunque la interfaz muestre cm y kg.

#### Scenario: Guardado en unidades SI
- **WHEN** el usuario introduce 178 cm de altura, 74,5 kg y 82 cm de cintura
- **THEN** se guardan `height_m` 1,78, `body_mass_kg` 74,5 y `waist_circumference_m` 0,82

#### Scenario: Campos opcionales vacíos
- **WHEN** el usuario deja sexo y cintura vacíos
- **THEN** el perfil se guarda con esos campos sin valor

#### Scenario: Valores fuera de rango
- **WHEN** el usuario introduce una edad menor de 16 o mayor de 100, una altura fuera de 1,00–2,50 m, un peso fuera de 30–300 kg o una cintura fuera de 0,40–2,00 m
- **THEN** el paso muestra el error junto al campo y no permite avanzar, y el núcleo también lo rechaza

### Requirement: Experiencia entrenando
La experiencia SHALL ser uno de: sin experiencia, principiante (menos de 6 meses),
intermedio (6 meses a 3 años) o avanzado (más de 3 años).

#### Scenario: Selección de experiencia
- **WHEN** el usuario elige "Intermedio"
- **THEN** se guarda `training_experience` = `intermediate`

### Requirement: Equipamiento disponible
El paso de equipamiento SHALL permitir marcar cualquier combinación de: gimnasio completo,
mancuernas, barras y discos, máquinas, poleas, kettlebells, bandas elásticas, barra de
dominadas, paralelas, balón medicinal, cajón de pliometría y entrenamiento sin material.

#### Scenario: Selección múltiple
- **WHEN** el usuario marca mancuernas, bandas elásticas y barra de dominadas
- **THEN** se guardan exactamente esos tres equipos

#### Scenario: Ningún equipo
- **WHEN** el usuario intenta avanzar sin marcar nada
- **THEN** se le pide marcar al menos una opción (puede ser "sin material")

### Requirement: Objetivos con uno principal
El paso de objetivos SHALL permitir elegir uno o varios de: salud y longevidad, fuerza,
hipertrofia, potencia, velocidad, VO2max y resistencia cardiovascular, agilidad, movilidad,
calistenia y control corporal, y MUST exigir exactamente un objetivo principal entre ellos.

#### Scenario: Varios objetivos y uno principal
- **WHEN** el usuario elige fuerza, movilidad e hipertrofia y marca hipertrofia como principal
- **THEN** se guardan los tres objetivos y solo hipertrofia como principal

#### Scenario: Principal no seleccionado
- **WHEN** el principal no está entre los objetivos elegidos o no hay principal
- **THEN** no se permite guardar y se indica el motivo

#### Scenario: Quitar el objetivo principal
- **WHEN** el usuario desmarca el objetivo que era principal
- **THEN** ese objetivo deja de ser principal y el paso pide elegir otro

### Requirement: Disponibilidad semanal
El paso de disponibilidad SHALL pedir los días de la semana disponibles (al menos uno), la
duración preferida de la sesión y la duración máxima por sesión, entre 10 minutos y 4
horas, con la preferida no mayor que la máxima.

#### Scenario: Disponibilidad válida
- **WHEN** el usuario elige lunes, miércoles y viernes, 60 minutos preferidos y 90 máximos
- **THEN** se guardan esos tres días, `preferred_session_duration_s` 3600 y `max_session_duration_s` 5400

#### Scenario: Preferida mayor que máxima
- **WHEN** la duración preferida supera la máxima
- **THEN** no se permite guardar y se indica el motivo

### Requirement: Guardado atómico del onboarding
Al terminar el último paso, el perfil, el equipamiento, los objetivos y la disponibilidad
SHALL guardarse en una sola operación: o se guarda todo o nada.

#### Scenario: Guardado correcto
- **WHEN** el usuario completa el último paso
- **THEN** todo queda guardado, se registra la fecha de finalización y se abre Hoy

#### Scenario: Fallo al guardar
- **WHEN** el guardado falla
- **THEN** no queda ningún dato parcial y el usuario puede reintentar sin perder lo introducido

### Requirement: Edición desde Ajustes
Ajustes SHALL permitir editar cualquiera de los cuatro pasos con las mismas validaciones
que el onboarding, partiendo de los valores guardados.

#### Scenario: Editar perfil
- **WHEN** el usuario cambia su peso en Ajustes y guarda
- **THEN** el nuevo valor queda guardado, se conserva el resto y la fecha de finalización del onboarding no cambia

#### Scenario: Cancelar edición
- **WHEN** el usuario sale de Ajustes sin guardar
- **THEN** los datos guardados no cambian

### Requirement: Persistencia del perfil
El perfil SHALL conservarse tras cerrar y reabrir la app.

#### Scenario: Reapertura
- **WHEN** el usuario completa el onboarding, cierra la app y la vuelve a abrir
- **THEN** ve Hoy y Ajustes muestra los mismos valores guardados

### Requirement: El onboarding termina con el plan listo
Al guardar el perfil por primera vez, la app SHALL generar y aplicar el plan y repartir las
sesiones en los días disponibles, y abrir Hoy. Si ya existen rutinas MUST NOT modificarlas. Si
la generación falla, el perfil MUST quedar guardado.

#### Scenario: Primer uso
- **WHEN** el usuario termina el onboarding con lunes, miércoles y viernes disponibles
- **THEN** ve Hoy con su primera sesión y el calendario con sesiones A y B alternas esos días

#### Scenario: Falla la generación
- **WHEN** el plan no se puede crear
- **THEN** el perfil está guardado y Hoy ofrece "Crear mi plan"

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

### Requirement: Un perfil para todos los módulos
La edad, el sexo, la altura y el peso SHALL editarse en un solo sitio, Ajustes, y usarse en Cuerpo y en
Comida. Al traer datos de Food OS MUST mantenerse el perfil que ya había en Plan OS.

#### Scenario: Editar el peso
- **WHEN** el usuario cambia su peso en Ajustes
- **THEN** Cuerpo y Comida usan el nuevo

#### Scenario: Perfiles distintos
- **WHEN** Food OS tenía 80 kg y Plan OS tiene 82 kg
- **THEN** tras la copia el perfil dice 82 kg y el objetivo diario copiado no cambia

### Requirement: Presentación de Plan OS
El primer paso del onboarding SHALL decir que la app reúne entrenamiento, comida y estudio, y que se empieza por el
entrenamiento. Los avisos de la app y el título de la ventana SHALL llamarla Plan OS.

#### Scenario: Primer arranque
- **WHEN** abre la app por primera vez
- **THEN** lee qué reúne Plan OS y que Comida y Aprender se ponen en marcha después

#### Scenario: Un solo nombre
- **WHEN** ve un aviso, un informe o el título de la ventana
- **THEN** pone Plan OS

### Requirement: Primer arranque sin opciones cortadas
En la ventana de un portátil, 1440 × 760, las opciones de una pregunta del primer arranque MUST NOT quedar cortadas por el pie.

#### Scenario: Cuánto lleva entrenando
- **WHEN** abre la app por primera vez
- **THEN** ve las cuatro opciones enteras encima de «Siguiente»
