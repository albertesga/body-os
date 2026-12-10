import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { DecisionRecord } from "../../ipc/bindings/DecisionRecord";
import type { RecommendationFeedback } from "../../ipc/bindings/RecommendationFeedback";
import { instantText } from "../goals/labels";
import { DECISION_LABELS, DISMISS_LABELS, FATIGUE_LEVELS, RULE_LABELS, RULE_ORDER, subjectName } from "./labels";

const PAGE_SIZE = 50;

// Decision log (append-only in the database) and usefulness per rule. The acceptance
// rate is shown only with 5 or more decisions of the rule.
export function FeedbackPanel(props: { today: string; onRestored: () => void }) {
  const [page, setPage] = useState(0);
  const [data, setData] = useState<RecommendationFeedback>();
  const [error, setError] = useState<string>();
  const [notice, setNotice] = useState<string>();

  const load = useCallback(() => {
    api.getRecommendationFeedback(page).then(setData, (e) => setError(errorMessage(e)));
  }, [page]);
  useEffect(load, [load]);

  async function restore(d: DecisionRecord) {
    try {
      await api.decideRecommendation(
        { key: d.key, evidence_key: d.snapshot.evidence_key, decision: "restored", reason: null, fatigue: null },
        props.today,
      );
      setNotice("Restaurada: volverá a mostrarse en Activas mientras siga detectándose.");
      props.onRestored();
      load();
    } catch (e) {
      if (isAppError(e) && e.kind === "stale") {
        setNotice("No se ha podido restaurar con estos datos; vuelve a intentarlo.");
        load();
      } else setError(errorMessage(e));
    }
  }

  if (error)
    return (
      <p className="banner banner-error" role="alert">
        {error}
      </p>
    );
  if (!data) return <p className="loading">Cargando…</p>;
  // The newest decision of each key is the one that can be restored.
  const seen = new Set<string>();
  const latest = new Set<number>();
  for (const d of data.decisions) {
    if (!seen.has(d.key)) {
      seen.add(d.key);
      latest.add(d.id);
    }
  }
  const pages = Math.max(1, Math.ceil(data.total / PAGE_SIZE));

  return (
    <div className="recs-feedback">
      {notice && (
        <p className="banner banner-ok" role="status">
          {notice}
        </p>
      )}
      <section aria-label="Utilidad por regla">
        <h2 className="recs-sub">Utilidad por regla</h2>
        <table className="report-table">
          <thead>
            <tr>
              <th scope="col">Regla</th>
              <th scope="col">Aceptadas</th>
              <th scope="col">Ignoradas</th>
              <th scope="col">Descartadas</th>
              <th scope="col">Motivos de descarte</th>
              <th scope="col">Tasa de aceptación</th>
            </tr>
          </thead>
          <tbody>
            {RULE_ORDER.map((id) => {
              const u = data.usefulness.find((x) => x.rule_id === id);
              return (
                <tr key={id}>
                  <th scope="row">{RULE_LABELS[id]}</th>
                  <td>{u?.accepted ?? 0}</td>
                  <td>{u?.ignored ?? 0}</td>
                  <td>{u?.dismissed ?? 0}</td>
                  <td className="small">{u && u.reasons.length > 0 ? u.reasons.map(([r, n]) => `${DISMISS_LABELS[r]}: ${n}`).join(" · ") : "—"}</td>
                  <td>{u?.acceptance_pct != null ? `${u.acceptance_pct} %` : "pocas decisiones"}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <p className="muted small">La tasa se muestra con 5 o más decisiones de la regla (criterio de producto, sin fuente).</p>
      </section>

      <section aria-label="Historial de decisiones">
        <h2 className="recs-sub">Historial de decisiones</h2>
        {data.decisions.length === 0 ? (
          <p className="report-empty">Aún no has decidido sobre ninguna recomendación.</p>
        ) : (
          <table className="report-table">
            <thead>
              <tr>
                <th scope="col">Fecha</th>
                <th scope="col">Regla</th>
                <th scope="col">Sobre</th>
                <th scope="col">Decisión</th>
                <th scope="col">Motivo</th>
                <th scope="col">Fatiga</th>
                <th scope="col">
                  <span className="sr-only">Acciones</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {data.decisions.map((d) => (
                <tr key={d.id}>
                  <th scope="row">{instantText(d.decided_at)}</th>
                  <td>
                    {RULE_LABELS[d.rule_id]} <span className="muted small">v{d.rule_version}</span>
                  </td>
                  <td>{subjectName(d.snapshot)}</td>
                  <td>{DECISION_LABELS[d.decision]}</td>
                  <td>{d.reason ? DISMISS_LABELS[d.reason] : "—"}</td>
                  <td>{d.fatigue === null ? "—" : `${d.fatigue} · ${FATIGUE_LEVELS[d.fatigue]}`}</td>
                  <td>
                    {latest.has(d.id) && data.restorable.includes(d.key) && (
                      <button type="button" className="btn btn-ghost small" onClick={() => void restore(d)}>
                        Restaurar
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {pages > 1 && (
          <div className="row">
            <button type="button" className="btn btn-ghost small" disabled={page === 0} onClick={() => setPage(page - 1)}>
              Anteriores
            </button>
            <span className="muted small">
              Página {page + 1} de {pages}
            </span>
            <button type="button" className="btn btn-ghost small" disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>
              Siguientes
            </button>
          </div>
        )}
      </section>
    </div>
  );
}
