## REMOVED Requirements

### Requirement: Navegación principal por módulos
**Reason**: Aprender ya tiene pantallas, así que cambia el menú y sobra el caso en que no aparecía.
**Migration**: Lo sustituye "Menú de los tres módulos", que conserva lo demás.

## ADDED Requirements

### Requirement: Menú de los tres módulos
La app SHALL mostrar en una barra lateral Hoy y Semana, comunes a todos; los grupos Cuerpo (Plan, Ejercicios,
Objetivos, Progreso), Comida (Recetas, Compra, Nutrición) y Aprender (Camino, Practicar, Biblioteca, Avance); y
Ajustes al pie. SHALL abrirse en Hoy. El destino actual SHALL llevar `aria-current="page"` y todos SHALL tener su
nombre visible entre 900 y 1440 px. Calendario MUST estar en Plan e Importar en Ajustes.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 por 900 px
- **THEN** se ven Hoy, Semana, los tres grupos y Ajustes con su nombre, sin desplazar la barra

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 900 por 640 px
- **THEN** cada destino conserva su icono y su nombre, y a los que no caben se llega desplazando la barra

#### Scenario: Ninguna función perdida
- **WHEN** el usuario abre Progreso
- **THEN** puede llegar con un clic a Historial, Medirte, Informes, Consejos y Mi cuerpo

#### Scenario: Atajo de teclado
- **WHEN** el usuario pulsa ⌘ (o Ctrl) con un número del 1 al 9 fuera de un campo de texto
- **THEN** la app abre el destino de esa posición del menú, con Hoy en el 1 y Semana en el 2
