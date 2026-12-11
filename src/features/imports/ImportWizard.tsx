import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { DataKind } from "../../ipc/bindings/DataKind";
import type { DuplicateReport } from "../../ipc/bindings/DuplicateReport";
import type { ImportAnalysis } from "../../ipc/bindings/ImportAnalysis";
import type { ImportResult } from "../../ipc/bindings/ImportResult";
import type { Mapping } from "../../ipc/bindings/Mapping";
import { formatNumber } from "../../shared/units";
import { instantText, sizeText } from "../goals/labels";
import { MappingEditor } from "./MappingEditor";
import { durationText, KIND_LABEL, REJECT_TEXT, SLEEP_NOTE, valueText } from "./labels";

const n = (v: bigint | number) => Number(v);
const when = (utc: string) => instantText(utc);

/**
 * Import flow: choose file → analysis → preview → column mapping (tables) → duplicates →
 * consent per kind of data → confirm → result. Nothing is stored before the last step and
 * nothing is marked beforehand. Existing data is never overwritten.
 */
export function ImportWizard(props: { onImported: () => void }) {
  const [analysis, setAnalysis] = useState<ImportAnalysis>();
  const [dups, setDups] = useState<DuplicateReport>();
  const [consent, setConsent] = useState<Set<DataKind>>(new Set());
  const [include, setInclude] = useState<Set<number>>(new Set());
  const [result, setResult] = useState<ImportResult>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  // Leaving the screen discards a staged file that was never confirmed.
  useEffect(
    () => () => {
      void api.cancelImport().catch(() => undefined);
    },
    [],
  );

  const reset = () => {
    setAnalysis(undefined);
    setDups(undefined);
    setConsent(new Set());
    setInclude(new Set());
    setResult(undefined);
    setError(undefined);
  };

  async function show(a: ImportAnalysis) {
    setAnalysis(a);
    setDups(undefined);
    setConsent(new Set());
    setInclude(new Set());
    if (a.kinds.length > 0) setDups(await api.checkImportDuplicates(a.token));
  }

  async function pick() {
    reset();
    setBusy(true);
    try {
      const a = await api.pickImportFile();
      if (a) await show(a);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function applyMapping(m: Mapping) {
    if (!analysis) return;
    setBusy(true);
    setError(undefined);
    try {
      await show(await api.setImportMapping(analysis.token, m));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function cancel() {
    try {
      await api.cancelImport();
    } catch {
      /* the staged file is discarded anyway */
    }
    reset();
  }

  async function confirm() {
    if (!analysis) return;
    setBusy(true);
    setError(undefined);
    try {
      const r = await api.confirmImport(analysis.token, { kinds: [...consent], include_probable: [...include] });
      setResult(r);
      props.onImported();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  const toggle = <T,>(s: Set<T>, v: T, on: boolean) => {
    const c = new Set(s);
    if (on) c.add(v);
    else c.delete(v);
    return c;
  };

  if (result && analysis) {
    const stored = result.per_kind.reduce((t, k) => t + n(k.inserted), 0);
    return (
      <section className="imp-step" aria-label="Resultado de la importación">
        <h2>Resultado</h2>
        {result.batch_id === null ? (
          <p className="banner banner-warn" role="status">
            No se ha guardado nada nuevo: lo marcado ya estaba importado o era un posible duplicado.
          </p>
        ) : (
          <p className="banner banner-ok" role="status">
            Importado desde «{analysis.file_name}»: {formatNumber(stored)} {stored === 1 ? "dato guardado" : "datos guardados"}. Puedes borrar este lote cuando quieras desde «Lotes y procedencia».
          </p>
        )}
        <ul className="imp-list">
          {result.per_kind.map((k) => (
            <li key={k.kind}>
              <strong>{KIND_LABEL[k.kind]}</strong>:{" "}
              {[
                `${n(k.inserted)} ${n(k.inserted) === 1 ? "nuevo" : "nuevos"}`,
                n(k.exact) ? `${n(k.exact)} ya estaban` : null,
                n(k.conflicts) ? `${n(k.conflicts)} con otro valor (se conserva el que ya tenías)` : null,
                n(k.probable_skipped) ? `${n(k.probable_skipped)} posibles duplicados sin importar` : null,
                n(k.not_consented) ? `${n(k.not_consented)} sin importar (no marcados)` : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            </li>
          ))}
        </ul>
        {result.rejects.length > 0 && (
          <p className="small muted">Descartado por no ser válido: {result.rejects.map((r) => `${n(r.count)} × ${REJECT_TEXT[r.reason]}`).join("; ")}.</p>
        )}
        <button type="button" className="btn btn-primary" onClick={reset}>
          Importar otro archivo
        </button>
      </section>
    );
  }

  if (!analysis) {
    return (
      <section className="imp-step" aria-label="Elegir archivo">
        <h2>Importar un archivo</h2>
        <p>
          Formatos: CSV, JSON, GPX, TCX y FIT. El archivo se lee en este equipo, no se sube a ningún sitio, y no se guarda nada hasta que lo confirmes.
        </p>
        <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void pick()}>
          {busy ? "Analizando…" : "Elegir archivo…"}
        </button>
        {busy && (
          <button type="button" className="btn btn-ghost" onClick={() => void api.cancelImport()}>
            Cancelar análisis
          </button>
        )}
        {error && (
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        )}
        <p className="small muted">
          Son datos de salud: se guardan solo en tu equipo y no se usan en el panel, los informes ni las recomendaciones.
        </p>
      </section>
    );
  }

  const a = analysis;
  const dupOf = (k: DataKind) => dups?.per_kind.find((d) => d.kind === k);
  const nothingNew = dups !== undefined && dups.per_kind.every((d) => n(d.new) === 0);
  return (
    <section className="imp-step" aria-label="Revisar importación">
      <h2>Revisar «{a.file_name}»</h2>
      <dl className="imp-facts">
        <div>
          <dt>Formato</dt>
          <dd>{a.adapter_label}</dd>
        </div>
        <div>
          <dt>Tamaño</dt>
          <dd>{sizeText(a.size_bytes)}</dd>
        </div>
        <div>
          <dt>Origen</dt>
          <dd>{a.source_name}</dd>
        </div>
        <div>
          <dt>Huella SHA-256</dt>
          <dd title={a.sha256}>{a.sha256.slice(0, 16)}…</dd>
        </div>
        <div>
          <dt>Registros leídos</dt>
          <dd>{formatNumber(n(a.records_read))}</dd>
        </div>
        {a.first_at && a.last_at && (
          <div>
            <dt>Periodo</dt>
            <dd>
              {when(a.first_at)} – {when(a.last_at)}
            </dd>
          </div>
        )}
      </dl>
      {a.notices.map((t) => (
        <p key={t} className="banner banner-warn" role="status">
          {t}
        </p>
      ))}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {a.columns && (
        <details open={a.needs_mapping || undefined}>
          <summary>Asignar columnas</summary>
          <MappingEditor key={a.token + (a.mapping ? "m" : "n")} columns={a.columns} mapping={a.mapping} defaultSource={a.source_name} suggested={a.mapping_suggested} busy={busy} onApply={(m) => void applyMapping(m)} />
        </details>
      )}

      {a.kinds.length > 0 && (
        <>
          <h3>Vista previa</h3>
          <table className="imp-table">
            <caption className="sr-only">Primeras filas que se importarían</caption>
            <thead>
              <tr>
                <th scope="col">Dato</th>
                <th scope="col">Fecha (hora local)</th>
                <th scope="col">Valor</th>
              </tr>
            </thead>
            <tbody>
              {a.preview.map((p, i) => (
                <tr key={i}>
                  <td>{KIND_LABEL[p.kind]}</td>
                  <td>{when(p.when_utc)}</td>
                  <td>{p.value}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {a.rejects.length > 0 && (
            <p className="small muted">
              No se importará: {a.rejects.map((r) => `${n(r.count)} × ${REJECT_TEXT[r.reason]}`).join("; ")}.
            </p>
          )}

          <fieldset className="imp-consent">
            <legend>¿Qué quieres importar?</legend>
            <p className="small muted">No hay nada marcado de antemano. Lo que no marques no se guarda.</p>
            {a.kinds.some((k) => k.kind === "sleep") && <p className="small muted">{SLEEP_NOTE}</p>}
            {a.kinds.map((k) => {
              const d = dupOf(k.kind);
              return (
                <label key={k.kind} className="check">
                  <input type="checkbox" checked={consent.has(k.kind)} onChange={(e) => setConsent((c) => toggle(c, k.kind, e.target.checked))} />
                  <span>
                    <strong>{KIND_LABEL[k.kind]}</strong> · {formatNumber(n(k.records))} {n(k.records) === 1 ? "registro" : "registros"}
                    {k.daily && n(k.records) !== n(k.rows) ? ` → ${formatNumber(n(k.rows))} ${n(k.rows) === 1 ? "resumen diario" : "resúmenes diarios"}` : ""}
                    {d && (
                      <span className="muted small">
                        {" "}
                        ({n(d.new)} {n(d.new) === 1 ? "nuevo" : "nuevos"} · {n(d.exact)} ya {n(d.exact) === 1 ? "importado" : "importados"} · {n(d.conflicts)} con otro valor)
                      </span>
                    )}
                  </span>
                </label>
              );
            })}
          </fieldset>

          {dups && dups.conflict_examples.length > 0 && (
            <div className="banner banner-warn" role="status">
              <strong>Mismo dato, otro valor.</strong> No se sobrescribe nada: se conserva lo que ya tienes y lo del archivo no se guarda.
              <ul className="imp-list">
                {dups.conflict_examples.map((c, i) => (
                  <li key={i}>
                    {KIND_LABEL[c.kind]} · {when(c.when)}: tienes {valueText(c.kind, c.existing)}, el archivo trae {valueText(c.kind, c.incoming)}
                  </li>
                ))}
              </ul>
            </div>
          )}

          {dups && dups.probable.length > 0 && (
            <fieldset className="imp-probable">
              <legend>Posibles actividades duplicadas</legend>
              <p className="small muted">
                Coinciden en hora de inicio (±2 min) y duración (±5 %) con una actividad de otra fuente. Por defecto no se importan.
              </p>
              {dups.probable.map((p) => (
                <label key={p.index} className="check">
                  <input type="checkbox" checked={include.has(p.index)} onChange={(e) => setInclude((s) => toggle(s, p.index, e.target.checked))} />
                  <span>
                    Importar también: {p.sport} · {when(p.start_utc)} · {durationText(p.duration_s)} ({p.source_name}) — parecida a la de {p.other_source_name}:{" "}
                    {when(p.other_start_utc)} · {durationText(p.other_duration_s)}
                  </span>
                </label>
              ))}
            </fieldset>
          )}
          {nothingNew && <p className="banner banner-warn">Todo lo de este archivo ya está importado: confirmar no añadirá nada.</p>}
        </>
      )}

      {a.kinds.length === 0 && !a.needs_mapping && <p className="banner banner-warn">No se ha encontrado ningún dato importable en este archivo.</p>}

      <div className="row">
        <button type="button" className="btn btn-primary" disabled={busy || consent.size === 0} onClick={() => void confirm()}>
          Importar lo marcado
        </button>
        <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void cancel()}>
          Cancelar
        </button>
        {consent.size === 0 && a.kinds.length > 0 && <span className="small muted">Marca al menos un tipo de dato.</span>}
      </div>
    </section>
  );
}
