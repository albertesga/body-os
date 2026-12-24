# learn-organization Specification

## Purpose

Ordenar las tarjetas con temas, colecciones, etiquetas y tipos propios.

## Requirements

### Requirement: Temas y colecciones
El usuario SHALL poder ordenar tarjetas en temas, que admiten subtemas, y en colecciones, y filtrar Tarjetas por ellos.
Una tarjeta SHALL poder estar en varias. Archivar un tema MUST NOT archivar sus tarjetas.

#### Scenario: Subtema
- **WHEN** crea "Phrasal verbs" dentro de "Vocabulario" y filtra por Vocabulario
- **THEN** ve también las tarjetas de Phrasal verbs

#### Scenario: Cambiar de qué es
- **WHEN** cambia un tema de Inglés a Retórica
- **THEN** el tema queda en Retórica, con sus tarjetas

#### Scenario: Círculo
- **WHEN** intenta meter un tema dentro de su propio subtema
- **THEN** la app lo dice y no lo hace

### Requirement: Etiquetas
SHALL poder filtrar por etiqueta, cambiarle el nombre y juntar dos.

#### Scenario: Juntar
- **WHEN** cambia "phrasal" por "phrasal verbs" y esa ya existe
- **THEN** queda una sola con las tarjetas de las dos

### Requirement: Tipos de tarjeta propios
En Ajustes SHALL poder crear un tipo de tarjeta con sus campos para cualquier dominio y cambiarlo. Un campo con datos
SHALL retirarse, nunca borrarse.

#### Scenario: Tipo propio
- **WHEN** crea "Receta de discurso" con los campos Gancho y Cierre
- **THEN** puede crear tarjetas de ese tipo

#### Scenario: Retirar un campo
- **WHEN** retira Cierre
- **THEN** deja de pedirse y las tarjetas que lo tenían lo conservan
