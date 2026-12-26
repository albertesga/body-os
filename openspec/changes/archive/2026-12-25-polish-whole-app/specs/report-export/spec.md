## MODIFIED Requirements

### Requirement: Diálogo nativo desde Rust
El comando de exportación SHALL abrir el diálogo nativo de guardar desde Rust con un nombre
sugerido (`plan-os-informe-AAAA-MM.pdf` o `plan-os-informe-AAAA.pdf`) y escribir el archivo.
La WebView MUST NOT recibir ni enviar rutas ni tener permisos de diálogo o de archivos.

#### Scenario: Exportar a PDF
- **WHEN** el usuario pulsa "Exportar PDF" en el informe de 2026-11 y elige una carpeta
- **THEN** se guarda `plan-os-informe-2026-11.pdf` y la app confirma con el nombre del archivo, sin la ruta completa

#### Scenario: Cancelar
- **WHEN** el usuario cierra el diálogo sin guardar
- **THEN** no se escribe ningún archivo y la app no muestra error

#### Scenario: Una exportación a la vez
- **WHEN** ya hay un diálogo de exportación abierto
- **THEN** una segunda petición se rechaza con un error tipado
