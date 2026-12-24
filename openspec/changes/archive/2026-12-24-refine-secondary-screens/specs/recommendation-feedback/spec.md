## MODIFIED Requirements

### Requirement: Visibilidad tras decidir
Una recomendación aceptada SHALL volver a mostrarse solo si cambian los datos que la
justifican; una ignorada, si cambian sus datos o pasan `ignore_days` días (14 por defecto,
criterio de producto); una descartada, solo si el usuario la restaura desde el historial.

#### Scenario: Ignorada y nuevos datos
- **WHEN** el usuario ignora un estancamiento y después registra otra sesión sin mejora
- **THEN** la recomendación vuelve a aparecer con la nueva sesión

#### Scenario: Restaurar
- **WHEN** el usuario restaura una recomendación descartada que sigue activa
- **THEN** vuelve a mostrarse en Consejos

### Requirement: Aceptar, ignorar o descartar
El usuario SHALL poder aceptar ("Lo tendré en cuenta"), ignorar ("Ahora no") o descartar ("No me
sirve") cada consejo; al descartar puede elegir un motivo (no aplica, incorrecta, ya lo sabía,
otro). Rust MUST recalcular la recomendación al decidir y guardar esa instantánea con la regla, su
versión, la confianza, la huella de datos y la fecha UTC; si ya no existe o sus datos cambiaron,
MUST devolver un error tipado y la UI recarga.

#### Scenario: Descartar con motivo
- **WHEN** el usuario descarta una diferencia entre lados con el motivo "ya lo sabía"
- **THEN** se guarda la decisión con motivo e instantánea y la tarjeta desaparece

#### Scenario: Datos cambiados
- **WHEN** el usuario decide sobre una recomendación cuyos datos cambiaron desde que se mostró
- **THEN** el comando devuelve un error de "recomendación desactualizada" y no se guarda nada
