# report-export Specification

## Purpose

Exportación de un informe guardado a PDF, CSV o JSON desde la instantánea, con el diálogo de guardar abierto en Rust y sin dar rutas ni permisos a la WebView.

## Requirements

### Requirement: Exportación desde la instantánea
La app SHALL exportar un informe guardado a PDF, CSV o JSON. Toda exportación MUST
generarse a partir de la instantánea guardada, no de datos recalculados.

#### Scenario: Exportar tras cambiar datos
- **WHEN** se exporta un informe después de registrar resultados nuevos de ese mes
- **THEN** el archivo contiene los valores de la instantánea, no los nuevos

### Requirement: Diálogo nativo desde Rust
El comando de exportación SHALL abrir el diálogo nativo de guardar desde Rust con un nombre
sugerido (`body-os-informe-AAAA-MM.pdf` o `body-os-informe-AAAA.pdf`) y escribir el archivo.
La WebView MUST NOT recibir ni enviar rutas ni tener permisos de diálogo o de archivos.

#### Scenario: Exportar a PDF
- **WHEN** el usuario pulsa "Exportar PDF" en el informe de 2026-11 y elige una carpeta
- **THEN** se guarda `body-os-informe-2026-11.pdf` y la app confirma con el nombre del archivo, sin la ruta completa

#### Scenario: Cancelar
- **WHEN** el usuario cierra el diálogo sin guardar
- **THEN** no se escribe ningún archivo y la app no muestra error

#### Scenario: Una exportación a la vez
- **WHEN** ya hay un diálogo de exportación abierto
- **THEN** una segunda petición se rechaza con un error tipado

### Requirement: PDF generado en Rust
El PDF SHALL generarse en Rust sin depender del motor web, con fuente embebida y sin acceso a
red ni a archivos distintos de la plantilla, los datos y la fuente.

#### Scenario: Mismo resultado en cualquier equipo
- **WHEN** se exporta el mismo informe dos veces
- **THEN** el contenido de las páginas es idéntico

### Requirement: Diseño profesional del PDF
El PDF SHALL tener portada (tipo, periodo, fecha de generación y "datos hasta"), índice,
tablas con unidades, un gráfico por serie, mapa anatómico, barras de progreso de objetivos,
comparaciones con estado en texto, numeración de páginas y pie con versión de métricas y
aviso de que la app no diagnostica. Números con coma decimal y la unidad de peso elegida.

#### Scenario: Estado legible sin color
- **WHEN** se imprime el PDF en blanco y negro
- **THEN** cada estado sigue leyéndose por su texto

#### Scenario: Informe sin datos
- **WHEN** se exporta un informe de un mes sin datos
- **THEN** el PDF se genera con cada sección diciendo "sin datos en este mes" y sin gráficos vacíos

### Requirement: CSV sin inyección de fórmulas
El CSV SHALL ser una tabla larga UTF-8 con cabecera, separador coma y comillas RFC 4180.
Todo campo de texto que empiece por `=`, `+`, `-`, `@`, tabulador o retorno de carro MUST
ir precedido de un apóstrofo y entre comillas; los campos numéricos MUST escribirse como
números con punto decimal.

#### Scenario: Nombre peligroso
- **WHEN** una métrica propia se llama `=HYPERLINK("http://x")`
- **THEN** el CSV contiene `"'=HYPERLINK(""http://x"")"` y ninguna celda empieza por `=`

#### Scenario: Números negativos
- **WHEN** un cambio absoluto es −0,6 kg
- **THEN** el campo numérico se escribe `-0.6` sin apóstrofo

### Requirement: JSON de la instantánea
El JSON SHALL ser la instantánea guardada tal cual, con versión de formato, fecha de
generación, periodo y datos de origen, en SI y con fechas ISO 8601.

#### Scenario: Ida y vuelta
- **WHEN** se exporta un informe a JSON y se lee el archivo
- **THEN** su contenido es igual a la instantánea guardada en la base de datos
