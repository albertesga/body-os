# food-log Specification

## Purpose

Apuntar lo que se come fuera del plan o distinto de él, y corregirlo o anularlo sin perder el historial.

## Requirements

### Requirement: Apuntar algo que has comido
Desde Hoy y Nutrición SHALL poder apuntarse una receta, un plato o alimentos sueltos con cantidad, día y hora, y decir si
está pesado o a ojo. SHALL contar en el día como lo demás y no cambiar lo planificado. MUST NOT admitir un día futuro.

#### Scenario: Un plátano
- **WHEN** apunta un plátano de 120 g a las 11:00
- **THEN** la energía de hoy lo suma y las comidas planificadas siguen pendientes

#### Scenario: A ojo
- **WHEN** lo apunta a ojo
- **THEN** el día dice que esa parte es estimada

#### Scenario: Con una alergia
- **WHEN** apunta algo que lleva un alérgeno suyo
- **THEN** la app avisa y deja apuntarlo, porque ya se ha comido

### Requirement: Ajustar lo que comiste
Al registrar una comida planificada, «Ya me la he comido» SHALL seguir siendo un toque. Aparte, SHALL poder cambiar
cantidades, quitar, añadir o cambiar ingredientes antes de registrarla, y guardar qué cambió respecto al plan. Las
cantidades SHALL llegar como están en el plato, también las que van en partes de una ración.

#### Scenario: Menos arroz
- **WHEN** había 200 g de arroz y registra 150 g
- **THEN** el día cuenta 150 g y el detalle dice que eran 200 g

#### Scenario: Un cuarto de ración
- **WHEN** el plato lleva 0,25 raciones de un alimento
- **THEN** al apuntarlo siguen siendo 0,25

### Requirement: Corregir y anular
Un registro SHALL poder corregirse o anularse cualquier día, y llevar notas. Corregir SHALL anular el anterior y crear
otro con sus notas. El anterior MUST conservarse y MUST NOT contar.

#### Scenario: Corregir ayer
- **WHEN** corrige la cena de ayer de 2 a 1 ración
- **THEN** ayer cuenta 1 ración y la exportación incluye también el registro anulado

#### Scenario: Anular
- **WHEN** anula una comida que venía del plan
- **THEN** la comida vuelve a pendiente
