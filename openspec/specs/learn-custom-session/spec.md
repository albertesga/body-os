# learn-custom-session Specification

## Purpose

Sesiones de estudio que el usuario prepara por partes, con su tiempo, su final y su historial.

## Requirements

### Requirement: Sesión a medida
El usuario SHALL poder preparar una sesión eligiendo dominio, un tema o una tarjeta si quiere, minutos y partes: calentar,
material nuevo, entender, recordar, practicar y reflexionar. SHALL haber un reparto propuesto para empezar sin tocar nada
más.

#### Scenario: Sin configurar
- **WHEN** elige Inglés y pulsa empezar
- **THEN** la sesión tiene las partes y minutos propuestos

#### Scenario: Una sola parte
- **WHEN** deja solo recordar
- **THEN** la sesión tiene esa única parte

#### Scenario: Ninguna parte
- **WHEN** las quita todas
- **THEN** la app lo dice y no empieza

### Requirement: Recorrido por partes
La sesión SHALL llevar por cada parte con lo que toca hacer, permitir saltarla o pararse, y no cortar al cumplirse su
tiempo. El tiempo en pausa MUST NOT contar. Una sesión sin terminar SHALL poder seguirse después.

#### Scenario: Pausa
- **WHEN** la para cinco minutos
- **THEN** esos minutos no cuentan

#### Scenario: Volver
- **WHEN** cierra la app a mitad y vuelve
- **THEN** Practicar ofrece seguirla o terminarla

### Requirement: Final e historial
Al terminar SHALL decir qué se hizo separando tiempo, tarjetas nuevas, repasos y producciones, y poder apuntar qué costó.
Practicar SHALL enseñar las sesiones anteriores.

#### Scenario: Terminar antes
- **WHEN** termina en la segunda parte
- **THEN** queda guardada con lo hecho y las demás partes como no hechas
