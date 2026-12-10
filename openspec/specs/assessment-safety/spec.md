# assessment-safety Specification

## Purpose

Reducir el riesgo de las pruebas fatigantes con una comprobación previa del día, pautas
de calentamiento y parada visibles y derivación a un profesional ante síntomas, sin
diagnosticar.

## Requirements

### Requirement: Comprobación previa a pruebas de alta intensidad
Antes de registrar una métrica de intensidad "máximo", la app SHALL pedir una comprobación
previa inspirada en el cribado de ACSM (Riebe et al. 2015, V), sin ser su algoritmo completo:
signos o síntomas (dolor u opresión torácica, mareo o desmayo, falta de aire inusual,
palpitaciones, otros síntomas que preocupen), enfermedad cardiovascular, metabólica o renal
conocida, dolor o lesión en la zona implicada, y experiencia con el ejercicio de la prueba.
La comprobación MUST valer solo ese día.

#### Scenario: Todo negativo
- **WHEN** el usuario responde "no" a síntomas, enfermedad y dolor y tiene experiencia
- **THEN** puede continuar con la prueba máxima

#### Scenario: Síntoma marcado
- **WHEN** el usuario marca mareo
- **THEN** la app no permite la prueba máxima ese día, muestra "Te recomendamos consultar con un profesional sanitario antes de hacer pruebas de alta intensidad" y ofrece pruebas no fatigantes

#### Scenario: Vale solo ese día
- **WHEN** el usuario hizo la comprobación ayer
- **THEN** hoy se le pide de nuevo antes de una prueba máxima

#### Scenario: Sin experiencia en 1RM
- **WHEN** el usuario es principiante y elige 1RM directo de press banca
- **THEN** la app propone en su lugar la serie estandarizada submáxima con e1RM

### Requirement: Alcance de la comprobación
Un síntoma marcado MUST bloquear ese día las pruebas máximas y submáximas, con la
derivación; enfermedad conocida o dolor en la zona bloquean solo las máximas. Las pruebas no
fatigantes MUST seguir disponibles. El resultado "apto" MUST NOT presentarse como un apto
médico.

#### Scenario: Síntoma y prueba submáxima
- **WHEN** el usuario marcó palpitaciones hoy y quiere registrar el test de 6 minutos marcha
- **THEN** la app no lo permite ese día y muestra la recomendación de consultar con un profesional

### Requirement: Pautas antes y durante la prueba
Cada ficha de intensidad "máximo" o "submáximo" SHALL mostrar antes de empezar el
calentamiento, los descansos y la pauta de parada: detener la prueba ante dolor, mareo,
dolor u opresión en el pecho, falta de aire desproporcionada, palpitaciones o cualquier
síntoma inusual, y no reanudarla ese día. El texto MUST NOT diagnosticar ni dar consejo
médico. Mientras no haya fuente V con localizador para la lista, se marca "sin referencia verificada".

#### Scenario: Pauta visible
- **WHEN** el usuario abre el protocolo del test de Cooper
- **THEN** ve el calentamiento y la pauta de parada antes del botón de registrar

#### Scenario: Prueba interrumpida
- **WHEN** el usuario marca un intento como "detenido por síntomas"
- **THEN** el intento se guarda como no válido, no cuenta en el resultado y se muestra la recomendación de consultar con un profesional

### Requirement: Privacidad de la comprobación
La app SHALL guardar de la comprobación solo fecha, resultado (apto, precaución o no apto) y
los ids de los ítems marcados, en local. MUST NOT enviarse fuera del dispositivo.

#### Scenario: Qué se guarda
- **WHEN** el usuario completa la comprobación con un ítem marcado
- **THEN** la base de datos contiene fecha, "no apto" y el id del ítem, sin texto libre
