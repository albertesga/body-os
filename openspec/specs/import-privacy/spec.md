# import-privacy Specification

## Purpose

Proteger los datos de salud importados: consentimiento granular por tipo de dato, nada transmitido, sin credenciales, registros sin contenido y avisos de que no diagnostican.

## Requirements

### Requirement: Importación voluntaria y consentimiento granular
Antes de confirmar, el sistema SHALL mostrar los tipos de dato detectados y SHALL importar
solo los que el usuario marque. Ninguno SHALL venir marcado por defecto.

#### Scenario: Consentir solo FC en reposo
- **WHEN** el archivo trae FC en reposo y peso y el usuario marca solo FC en reposo
- **THEN** solo se guardan filas de FC en reposo y el lote registra ese consentimiento

#### Scenario: Sin consentimiento
- **WHEN** no se marca ningún tipo
- **THEN** el botón Confirmar está desactivado y `confirm_import` rechaza la petición

### Requirement: Sin transmisión
El sistema SHALL no enviar datos personales ni del archivo fuera del dispositivo y SHALL no
añadir permisos de red, plugins `fs`, `shell` ni `http`.

#### Scenario: Capability
- **WHEN** se inspecciona `src-tauri/capabilities/main.json` y `tauri.conf.json`
- **THEN** solo añade permisos `allow-*` de comandos propios y la CSP no cambia (test)

### Requirement: Credenciales
La fase no SHALL guardar credenciales, tokens ni claves de API. Un adapter futuro de API SHALL
requerir una decisión explícita y almacenar secretos solo en el llavero del sistema.

#### Scenario: Esquema sin secretos
- **WHEN** se revisa la migración 0010
- **THEN** no existen columnas de token, clave o contraseña

### Requirement: Registros sin contenido
Los mensajes de error y los registros SHALL no incluir valores de salud ni rutas completas; solo
tipo de error, formato y números de línea o registro.

#### Scenario: Error de CSV
- **WHEN** falla una fila
- **THEN** el error indica el número de fila y el motivo, no su contenido

### Requirement: Aviso de salud
La pantalla SHALL indicar que los datos importados son de otro dispositivo, que no diagnostican
y que ante síntomas debe consultarse a un profesional.

#### Scenario: Texto visible
- **WHEN** se abre Datos importados
- **THEN** aparecen "dato importado" y "no sustituye a un profesional de la salud"

### Requirement: Export de Apple Health sin salir del equipo
La importación de `export.zip` SHALL leerse solo desde el archivo elegido en el diálogo
nativo abierto por Rust, SHALL no extraer contenido a disco ni transmitirlo, y SHALL no
importar nada sin consentimiento por tipo de dato (incluido el sueño), sin ninguno marcado
de antemano.

#### Scenario: Nada marcado
- **WHEN** se analiza un export de Apple Health
- **THEN** ninguna casilla está marcada y confirmar no está disponible hasta marcar una

#### Scenario: Sin escritura a disco
- **WHEN** se analiza un `export.zip`
- **THEN** no se crea ningún archivo temporal con su contenido
