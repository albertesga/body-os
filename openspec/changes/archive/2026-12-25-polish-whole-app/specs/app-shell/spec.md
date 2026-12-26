## ADDED Requirements

### Requirement: Un fallo no deja la app en blanco
Si una pantalla falla al mostrarse, la app SHALL decirlo en su sitio, sin detalles internos, y ofrecer volver a intentarlo e ir
a Hoy. El menú MUST seguir funcionando.

#### Scenario: Pantalla que falla
- **WHEN** Progreso falla al mostrarse
- **THEN** el menú sigue ahí, se lee qué ha pasado y se puede reintentar o ir a otra pantalla

### Requirement: Solo cuenta la última petición
Cuando el usuario cambia de semana, filtro o ejercicio antes de que llegue la respuesta anterior, la pantalla MUST mostrar la
de lo último que pidió.

#### Scenario: Pasar semanas deprisa
- **WHEN** pulsa dos veces la semana siguiente y la primera respuesta llega la última
- **THEN** ve la segunda semana

#### Scenario: Doble clic en cargar más
- **WHEN** pulsa dos veces seguidas "Cargar más" en el historial
- **THEN** ningún entrenamiento sale repetido

### Requirement: Los estilos de un módulo no cambian otro
Una clase con estilo propio en Comida o Aprender MUST NOT coincidir con otra de Cuerpo, salvo las compartidas a propósito.

#### Scenario: Detalle de un objetivo
- **WHEN** abre un objetivo o crea uno a su medida
- **THEN** la pantalla usa todo su ancho y sus botones no llevan el borde de las metas de Aprender

#### Scenario: Clase repetida
- **WHEN** una hoja de Aprender define una clase que ya usa Cuerpo
- **THEN** un test falla y dice cuál

## MODIFIED Requirements

### Requirement: Ajustes en una sola pantalla
La pantalla de Ajustes SHALL reunir sus secciones en un menú agrupado: tu perfil, Cuerpo, Comida y estudio, y la app. SHALL
incluir la configuración de entrenamiento (unidad de peso e incrementos) como una sección de su menú, dentro del
mismo contenedor desplazable.

#### Scenario: Abrir ajustes de entrenamiento
- **WHEN** el usuario elige "Entrenamiento" en el menú de Ajustes
- **THEN** ve la unidad de peso y los incrementos dentro de la pantalla de Ajustes, con el mismo margen que el perfil

#### Scenario: Encontrar una sección
- **WHEN** abre Ajustes
- **THEN** Equipamiento, Objetivos, Disponibilidad y Entrenamiento están bajo Cuerpo, y Comida y Aprender en su grupo
