## REMOVED Requirements

### Requirement: Navegación principal de cinco destinos
**Reason**: Hoy y Semana dejan de ser de un solo módulo y Comida pasa a tener pantallas.
**Migration**: la sustituye "Navegación principal por módulos", que conserva todos los destinos de Cuerpo.

## ADDED Requirements

### Requirement: Navegación principal por módulos
La app SHALL mostrar en una barra lateral Hoy y Semana, comunes a todos los módulos; el grupo Cuerpo con
Plan, Ejercicios, Objetivos y Progreso; el grupo Comida con Recetas, Compra y Nutrición; y Ajustes al pie.
El destino actual SHALL llevar `aria-current="page"` y todos SHALL tener su nombre visible entre 900 y
1440 px. SHALL abrirse en Hoy. Calendario MUST estar en Plan, Importar en Ajustes y el resto de vistas de
Cuerpo en Progreso. Un módulo sin pantallas MUST NOT aparecer en el menú.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** se ven Hoy, Semana, los grupos Cuerpo y Comida y Ajustes con su nombre, sin scroll horizontal

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 por 640 px
- **THEN** cada destino conserva su icono y su nombre, y a los que no caben se llega desplazando la barra

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 9 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú, con Hoy en el 1 y Semana en el 2

#### Scenario: Aprender sin pantallas
- **WHEN** el módulo Aprender todavía no tiene pantallas
- **THEN** no aparece en el menú, aunque su tema se pueda usar en la semana
