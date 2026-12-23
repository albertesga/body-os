## ADDED Requirements

### Requirement: Entrada visual a las evaluaciones
La pantalla "Medirte" SHALL mostrar primero las métricas con resultados, con su último valor y su
fecha, y después las ocho categorías como tarjetas ilustradas. Elegir una categoría SHALL mostrar
sus pruebas con clase de evidencia e intensidad. Los filtros y "Comparar meses" SHALL seguir
disponibles en segundo plano. Si los últimos valores no se pueden leer, las categorías MUST
funcionar igual.

#### Scenario: Primera visita
- **WHEN** el usuario no tiene ningún resultado
- **THEN** ve las ocho categorías ilustradas y una frase que invita a empezar por peso y cintura

#### Scenario: Último valor
- **WHEN** el usuario registró 74 kg de peso el 9 de diciembre
- **THEN** "Peso" aparece arriba con 74 kg y su fecha, y al pulsarlo se abre su ficha

#### Scenario: Elegir categoría
- **WHEN** el usuario pulsa "Potencia y saltos"
- **THEN** ve sus pruebas con su clase de evidencia y puede volver a las categorías
