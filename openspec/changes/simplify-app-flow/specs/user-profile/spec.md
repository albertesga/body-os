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
