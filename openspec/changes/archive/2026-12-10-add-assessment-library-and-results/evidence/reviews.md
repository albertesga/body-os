# Revisiones (2026-12-10)

Tres revisores sobre el commit 5357df6. Todo lo bloqueante está corregido; abajo, lo que no.

## tauri-security-reviewer

Sin bloqueantes. Corregido: la corrección saltaba la comprobación previa y la regla del 1RM
directo (medio); la carrera en doble corrección devolvía `Internal`; faltaban CHECK en cinco
columnas de enum; `check_id` aceptaba cualquier alfabeto. Comandos, capability y
`generate_handler!` desde submódulo revisados sin hallazgos.

## fitness-evidence-reviewer

Bloqueantes corregidos: clase "validada" sin datos leídos (B1), texto de plancha lateral
sin verificar (B2), síntomas que no bloqueaban submáximas (B3), esfuerzos máximos marcados
como submáximos (B4). Menores corregidos: M1–M13 y M15 (convenciones de la app marcadas como
tales, Epley sin nombrar, hip thrust como extrapolación con Nuzzo 2024, 505 renombrado,
MDC95 de knee-to-wall marcado como derivado, texto de "apto" suavizado, "inspirada en"
Riebe y "otros síntomas"). M14: el aviso de corrección de Molina-Garcia 2022 se comprobó en
PMC ("See Sports Med. 2026 Oct 13"); su contenido no se ha leído y así consta.

Sin hacer: M12 pide contrastar la lista completa de signos y síntomas con Riebe 2015; no se
ha podido leer el artículo, por eso la app dice "inspirada en" y añade "otros síntomas".

## spec-verifier

"NO LISTO" con 8 bloqueantes, todos corregidos con código y test: diferencia entre lados,
condiciones y aviso de cronometraje al comparar, "sin dato verificado" por estadístico,
clase del peso alineada en la spec (personal), texto "ambos valores son estimaciones" solo
si lo son los dos, test de que terminar un entrenamiento no crea resultados de evaluación,
pauta antes de registrar, y tests de UI de 5.2, 5.3 y 5.5. Menores corregidos: series del
gráfico no dibujadas se nombran, cita legible del umbral, "no apto" ofrece las no fatigantes,
test de comprobación de ayer, archivadas y obsoletas visibles con un filtro, nombre y
versión guardados en el historial, test de `metric_version`, escenario de 742 kg, clase en
formulario y comparación, masa corporal del perfil por defecto.

## Checks tras las correcciones

`openspec validate --strict`, `cargo fmt --check`, clippy `-D warnings` (domain, storage),
`cargo test` (302 + 50), crate temporal con la lógica de src-tauri y los módulos de
entrenamiento (79), vitest (130), lint y `tsc`. src-tauri no compila en el contenedor (falta
WebKitGTK): lo compila CI.
