## MODIFIED Requirements

### Requirement: Navegación principal de cinco destinos
La app SHALL mostrar en una barra lateral Semana, el grupo Cuerpo con sus cinco destinos (Hoy, Plan,
Ejercicios, Objetivos y Progreso) y Ajustes al pie, con el actual marcado con `aria-current="page"` y
todos con su nombre visible entre 900 y 1440 px. SHALL abrirse en Hoy. Calendario MUST estar en
Plan, Importar en Ajustes y el resto de vistas de Cuerpo en Progreso. Un módulo sin pantallas MUST
NOT aparecer en el menú.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px de ancho
- **THEN** se ven Semana, el grupo Cuerpo con sus cinco destinos y Ajustes con su nombre, sin scroll horizontal

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 px de ancho
- **THEN** la barra se estrecha y cada destino conserva su icono y su nombre visible

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 6 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú, con Semana en el 1

#### Scenario: Comida sin pantallas
- **WHEN** el módulo de Comida todavía no tiene pantallas
- **THEN** no aparece en el menú, aunque su tema se pueda usar en la semana
