# Tasks

## 1. Adapter de Apple Health

- [x] 1.1 Dependencia `zip` (solo `deflate`), lector del zip sin extraer a disco con conteo real de bytes, selección de la entrada XML por contenido y límites; tests de "Zip con export.xml", "Nombre de entrada distinto", "Zip sin datos", "Bomba de descompresión"
- [x] 1.2 Adapter `apple_health_export` con `Record` y `Workout`, unidades por lista blanca, agregados diarios por fuente y tipos ignorados; tests de "Pasos de dos dispositivos", "Tipo desconocido", "Unidad desconocida", entidades XML y cancelación
- [x] 1.3 Prueba de volumen (120 000 registros sintéticos plegados en un agregado; 1 M no ejecutado) y fuzz de humo del adapter

## 2. Sueño y almacenamiento

- [x] 2.1 Migración `0011_imported_sleep.sql` (tabla, triggers, solo inserción, borrado por lote) y repositorio; tests de actualización desde v10, borrado de lote y duplicados
- [x] 2.2 Agrupación de sesiones y noches (unión de intervalos, hueco de 2 h, siesta, `Asleep` obsoleto); tests de "Noche con etapas", "Muestras repetidas", "Siesta", "Valor obsoleto"
- [x] 2.3 Servicio: `DataKind::Sleep` en análisis, duplicados, consentimiento, resultado, vistas y borrado; tests de consentimiento propio y de reimportar; test de arquitectura (dashboard/informes siguen sin leer lo importado)
- [x] 2.4 `pick_import_file` con `zip`/`xml` en el filtro y estado `available` de Apple Health por archivo; revisión con `tauri-security-reviewer`

## 3. Interfaz

- [x] 3.1 Sueño en el asistente (casilla propia, vista previa) y en Lotes (tabla de noches) con el aviso fijo; tests `mockIPC`
- [x] 3.2 Pestaña Fuentes con tarjetas, guía de exportación y acceso a Importar; tests `mockIPC`
- [x] 3.3 Capturas a 1440 y 900 px

## 4. Documentación y verificación

- [x] 4.1 `ios-companion-scope.md` copiado a `docs/` y enlazado desde CLAUDE.md/README si procede (solo documento)
- [x] 4.2 `openspec validate --strict`, `cargo fmt --check`, `clippy -D warnings`, `cargo test`, lint, typecheck y tests de frontend; revisión con `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer`; fases 1–10 operativas

## Evidencia y deuda conocida

- Capturas: `body-os-specs/add-apple-health-import-and-adapters/evidence/` (1440 y 900 px, datos simulados).
- Revisores: seguridad (bloqueante de capability corregido), evidencia (aviso de despertares añadido), verificador.
- Sin test: bomba de descompresión de extremo a extremo (límite de 4 GiB; solo test unitario del contador), `MAX_RECORDS` de 100 M, volumen de 1 M de registros y la ausencia de escritura a disco (solo por inspección).
