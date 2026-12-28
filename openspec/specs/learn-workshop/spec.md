# learn-workshop Specification

## Purpose

Aprender haciendo: sesiones de una hora con un vídeo, una práctica fuera de la app y un cierre que deja algo terminado.

## Requirements

### Requirement: Sesión de una hora con teoría y práctica
Una sesión de taller SHALL durar 60 minutos en tres partes: ver un vídeo, practicar con pasos que se marcan y cerrar apuntando qué ha quedado.
La práctica SHALL tener al menos 30 minutos y decir qué hay al acabar. El usuario SHALL poder saltar partes, parar y seguir. MUST NOT cortarse
al cumplirse el tiempo ni conectarse a internet hasta que el usuario pulse el vídeo.

#### Scenario: Primera sesión
- **WHEN** elige Producción musical y pulsa "Empezar" en "Conoce Live"
- **THEN** ve el vídeo por pulsar, después los pasos de la práctica y al final el cierre

#### Scenario: Vídeo que ya no está
- **WHEN** el vídeo no se puede ver o no hay conexión
- **THEN** la app lo dice y deja pasar a la práctica

#### Scenario: Volver a medias
- **WHEN** marca dos pasos, sale y vuelve
- **THEN** sigue en la práctica con los dos pasos marcados

### Requirement: Continuidad de la canción
Cada sesión SHALL enseñar lo que el usuario apuntó en la anterior de la misma canción.

#### Scenario: Segunda sesión de la canción 1
- **WHEN** en "Ritmo de techno" apuntó "Nocturna, 130 bpm, la menor" y abre "Swing y percusión"
- **THEN** ve esa nota antes de practicar

### Requirement: Dispositivos de Live
Un paso que pida un dispositivo que no está en todas las ediciones de Live MUST decirlo y dar una alternativa.

#### Scenario: Sin Operator
- **WHEN** abre "Síntesis FM"
- **THEN** ve qué usar si su edición no trae Operator
