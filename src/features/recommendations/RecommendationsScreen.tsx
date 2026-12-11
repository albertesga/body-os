import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { RecommendationsView } from "../../ipc/bindings/RecommendationsView";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { fmtDay } from "../dashboard/labels";
import { FeedbackPanel } from "./FeedbackPanel";
import { type Decide, type Navigate, OptionList, RecommendationCard } from "./RecommendationCard";
import { RulesPanel } from "./RulesPanel";
import { COVERAGE_LABELS, EMPTY_TEXT, NOTHING_CHANGED, RULE_LABELS, RULE_ORDER, plural } from "./labels";
import { EmptyState } from "../../app/EmptyState";

type Tab = "active" | "feedback" | "rules";

// Recommendations are computed in Rust each time the screen opens. Deciding only
// records the decision: the plan, calendar, goals and assessments never change here.
export function RecommendationsScreen(props: { today: string; onNavigate: Navigate }) {
  const [tab, setTab] = useState<Tab>("active");
  const [view, setView] = useState<RecommendationsView>();
  const [wu, setWu] = useState<WeightUnit>("kg");
  const [error, setError] = useState<string>();
  const [notice, setNotice] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [accepted, setAccepted] = useState<RuleRecommendation | null>(null);

  const load = useCallback(() => {
    api.getRecommendations(props.today).then(
      (v) => {
        setView(v);
        setError(undefined);
      },
      (e) => setError(errorMessage(e)),
    );
  }, [props.today]);

  useEffect(() => {
    load();
    api.getTrainingSettings().then((s) => setWu(s.weight_unit), () => setWu("kg"));
  }, [load]);

  const decide: Decide = async (rec, decision, reason, fatigue) => {
    setBusy(true);
    setNotice(undefined);
    try {
      const v = await api.decideRecommendation({ key: rec.key, evidence_key: rec.evidence_key, decision, reason, fatigue }, props.today);
      setView(v);
      setAccepted(decision === "accepted" ? rec : null);
      setNotice(decision === "accepted" ? undefined : decision === "ignored" ? "Recomendación ignorada." : "Recomendación descartada.");
    } catch (e) {
      if (isAppError(e) && e.kind === "stale") {
        setNotice("Los datos de esta recomendación han cambiado: se ha recalculado. No se ha guardado nada.");
        load();
      } else setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="recs">
      <div className="recs-head">
        <h1>Recomendaciones</h1>
        <div className="segmented" role="tablist" aria-label="Vista">
          <button type="button" role="tab" aria-selected={tab === "active"} className="btn btn-ghost" onClick={() => setTab("active")}>
            Activas
          </button>
          <button type="button" role="tab" aria-selected={tab === "feedback"} className="btn btn-ghost" onClick={() => setTab("feedback")}>
            Historial y utilidad
          </button>
          <button type="button" role="tab" aria-selected={tab === "rules"} className="btn btn-ghost" onClick={() => setTab("rules")}>
            Reglas
          </button>
        </div>
      </div>
      <p className="muted small">
        Reglas fijas calculadas en este equipo con tus datos, sin conexión ni IA. Son sugerencias para revisar: tú decides si cambias algo.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {tab === "feedback" ? (
        <FeedbackPanel today={props.today} onRestored={load} />
      ) : tab === "rules" ? (
        view ? <RulesPanel view={view} onSaved={load} /> : <p className="loading">Cargando…</p>
      ) : !view ? (
        !error && <p className="loading">Cargando…</p>
      ) : (
        <>
          {notice && (
            <p className="banner banner-warn" role="status">
              {notice}
            </p>
          )}
          {accepted && (
            <div className="banner banner-ok rec-accepted" role="status">
              <p>
                Recomendación aceptada. {NOTHING_CHANGED} Si quieres actuar, hazlo tú desde aquí:
              </p>
              <OptionList rec={accepted} onNavigate={props.onNavigate} />
            </div>
          )}
          <p className="muted small">
            Calculadas para el {fmtDay(view.computed_on)}.
            {view.hidden > 0 && ` ${plural(view.hidden, "recomendación oculta", "recomendaciones ocultas")} por tus decisiones (ver Historial).`}
          </p>
          {view.items.length === 0 ? (
            <EmptyState title="Sin recomendaciones activas">{EMPTY_TEXT}</EmptyState>
          ) : (
            <div className="rec-list">
              {view.items.map((r) => (
                <RecommendationCard key={r.key} rec={r} wu={wu} busy={busy} onDecide={decide} onNavigate={props.onNavigate} />
              ))}
            </div>
          )}
          <section aria-label="Estado de cada regla">
            <h2 className="recs-sub">Estado de cada regla</h2>
            <ul className="rec-coverage small">
              {RULE_ORDER.map((id) => {
                const c = view.coverage.find((x) => x.rule_id === id);
                return (
                  <li key={id} data-status={c?.status}>
                    {RULE_LABELS[id]}: {c ? COVERAGE_LABELS[c.status] : COVERAGE_LABELS["missing-data"]}
                  </li>
                );
              })}
            </ul>
          </section>
        </>
      )}
    </main>
  );
}
