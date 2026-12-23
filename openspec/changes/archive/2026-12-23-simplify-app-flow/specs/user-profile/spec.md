## MODIFIED Requirements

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

### Requirement: Guardado atómico del onboarding
Al terminar el último paso, el perfil, el equipamiento, los objetivos y la disponibilidad
SHALL guardarse en una sola operación: o se guarda todo o nada.

#### Scenario: Guardado correcto
- **WHEN** el usuario completa el último paso
- **THEN** todo queda guardado, se registra la fecha de finalización y se abre Hoy

#### Scenario: Fallo al guardar
- **WHEN** el guardado falla
- **THEN** no queda ningún dato parcial y el usuario puede reintentar sin perder lo introducido

### Requirement: Persistencia del perfil
El perfil SHALL conservarse tras cerrar y reabrir la app.

#### Scenario: Reapertura
- **WHEN** el usuario completa el onboarding, cierra la app y la vuelve a abrir
- **THEN** ve Hoy y Ajustes muestra los mismos valores guardados

## ADDED Requirements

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
