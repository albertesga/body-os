# Revisiones de la fase 1 (2026-12-10)

| Revisor | Resultado | Correcciones aplicadas |
|---|---|---|
| `spec-verifier` | Sin bloqueantes | Opción de mover en la confirmación; versión completada por fecha de la sesión; volumen de plantilla sin duplicados ni archivadas; patrón A/B asignado por tipo; nombres de variante (A2 → A3); tests de PatternEditor, variante, archivado, hueco vacío de flexión de rodilla, icono de pádel y nota de fallo |
| `tauri-security-reviewer` | Sin bloqueantes (1 media, 6 bajas) | Media: «hoy» de la interfaz solo a ±1 día de la fecha UTC (`CivilDate::parse_local_today`). Bajas: no omitir completadas ni días libres; `DELETE` nunca borra completadas; máximo 10 entradas por día; rutinas archivadas no se editan ni copian; archivar limpia patrón y sesiones futuras del patrón. La baja 7 (cosmética) no se aplicó |
| `fitness-evidence-reviewer` | 2 bloqueantes | Cribado y menores (`effective_goal`: aviso con fuerza/potencia; menores de 18 → tabla de salud y derivación); tabla de valores por defecto de la skill alineada con ACSM 2026. Menores: textos de cuerpo completo, ≥10 series, fallo con evidencia limitada para potencia, base «reps × series ≤ 24», series mínimas verificadas y valor por defecto heurístico |
