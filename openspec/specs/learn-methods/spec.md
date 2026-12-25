# learn-methods Specification

## Purpose

Todos los métodos de práctica con su respaldo, sus ejercicios y la repetición de una práctica cada semana.

## Requirements

### Requirement: Todos los métodos
Practicar SHALL listar los métodos de cada dominio con para qué sirven y el respaldo que tienen. La ficha de cada uno SHALL
decir qué entrena, con sus estudios, y dejar empezarlo. MUST NOT presentar una costumbre práctica como evidencia científica.

#### Scenario: Respaldo
- **WHEN** abre un método sin estudios verificados
- **THEN** lee que es una costumbre práctica

#### Scenario: Faltan tarjetas
- **WHEN** el método necesita tarjetas que no tiene
- **THEN** dice qué falta en vez de abrir un ejercicio vacío

### Requirement: Ejercicio por método
Cada método SHALL proponer una tarea según su forma: recordar, completar, elegir, ordenar, rellenar apartados, varias
respuestas, hablar con tiempo o anotar. La solución MUST estar oculta hasta intentarlo. Lo hecho SHALL guardarse sin
poder cambiarse después.

#### Scenario: Apartados
- **WHEN** elige reconstruir un argumento
- **THEN** rellena sus partes, compara con la tarjeta y valora con los criterios del método

### Requirement: Repetir una práctica
El usuario SHALL poder pedir que una habilidad (hablar, argumentar, contar historias, analizar fuentes o hacer humor)
vuelva varias veces por semana. La fecha SHALL salir de cómo fue la última vez,
y Practicar SHALL decir qué toca y por qué. MUST NOT acumular retrasos.

#### Scenario: Fue mal
- **WHEN** la última vez falló
- **THEN** vuelve antes, y se explica

### Requirement: Lo que has hecho
Practicar SHALL reunir por dominio los textos y discursos propios con su fecha y su método.

#### Scenario: Argumentos
- **WHEN** ha escrito tres argumentos en Retórica
- **THEN** los ve juntos, del más nuevo al más antiguo
