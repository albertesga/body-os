## ADDED Requirements

### Requirement: Descontar lo que hay en casa
La lista SHALL restar lo que hay en casa con cantidad conocida y decir cuánto resta. Un peso ya cocinado MUST NOT restarse
de uno crudo.

#### Scenario: Parte en casa
- **WHEN** hacen falta 450 g de pollo y hay 200 g
- **THEN** la línea dice 250 g y que hay 200 g en casa

#### Scenario: Todo en casa
- **WHEN** hay de sobra
- **THEN** la línea aparece como "En casa" y no cuenta en lo pendiente

#### Scenario: Sin cantidad
- **WHEN** hay aceite en casa sin decir cuánto
- **THEN** la línea lo dice y no resta nada

### Requirement: Detalle de una línea
Al abrir una línea SHALL verse para qué comidas es y poder fijar otra cantidad, volver a la calculada, cambiar su sección y
escribir su precio. Lo quitado SHALL poder recuperarse. Lo fijado MUST conservarse cuando cambian las comidas.

#### Scenario: Fijar cantidad
- **WHEN** fija 1 kg de arroz y después cambia una cena
- **THEN** la línea sigue en 1 kg y dice cuánto pide el plan

#### Scenario: Recuperar
- **WHEN** quitó la leche por error
- **THEN** la encuentra en "Quitado" y la recupera

### Requirement: Guardar la lista en un fichero
SHALL poder guardarse la lista en texto o CSV donde elija el usuario. MUST NOT llevar datos de salud: ni objetivos ni
alergias.

#### Scenario: CSV
- **WHEN** la guarda en CSV
- **THEN** el fichero tiene sección, producto, cantidad y si está marcado
