import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { RecommendationsView } from "../../ipc/bindings/RecommendationsView";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { Fold } from "../../shared/Fold";
import type { ById } from "../../shared/pictures";
import { useHeadingFocus } from "../../shared/useHeadingFocus";
import { fmtDay } from "../dashboard/labels";
import { FeedbackPanel } from "./FeedbackPanel";
import { type Decide, type Navigate, OptionList, RecommendationCard } from "./RecommendationCard";
import { RulesPanel } from "./RulesPanel";
import { COVERAGE_LABELS, EMPTY_TEXT, NOTHING_CHANGED, RULE_HINTS, RULE_LABELS, RULE_ORDER, plural } from "./labels";
import { useAdviceLook } from "./useAdviceLook";
import { EmptyState } from "../../app/EmptyState";

const NO_ITEMS: RuleRecommendation[] = [];
const NO_EXERCISES: ById = new Map();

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
  const [byId, setById] = useState<ById>(NO_EXERCISES);
  const title = useHeadingFocus(tab);
  const lookOf = useAdviceLook(view?.items ?? NO_ITEMS, byId, props.today);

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
    api.getExerciseLibrary().then((l) => setById(new Map(l.exercises.map((e) => [e.id, e]))), () => setById(NO_EXERCISES));
    api.getTrainingSettings().then((s) => setWu(s.weight_unit), () => setWu("kg"));
  }, [load]);

  const decide: Decide = async (rec, decision, reason, fatigue) => {
    setBusy(true);
    setNotice(undefined);
    try {
      const v = await api.decideRecommendation({ key: rec.key, evidence_key: rec.evidence_key, decision, reason, fatigue }, props.today);
      setView(v);
      setAccepted(decision === "accepted" ? rec : null);
      setNotice(decision === "accepted" ? undefined : decision === "ignored" ? "Hecho: no volverá a salir durante un tiempo, salvo que cambien tus datos." : "Hecho: consejo quitado. Puedes recuperarlo en «Tus decisiones».");
    } catch (e) {
      if (isAppError(e) && e.kind === "stale") {
        setNotice("Los datos de este consejo han cambiado: se ha recalculado. No se ha guardado nada.");
        load();
      } else setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="recs">
      <h1 ref={title} tabIndex={-1}>
        Consejos
      </h1>
      <p className="muted">Salen de tus datos con reglas fijas, en este equipo y sin IA. Tú decides si cambias algo.</p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {tab !== "active" && (
        <button type="button" className="as-link" onClick={() => setTab("active")}>
          ‹ Volver a los consejos
        </button>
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
                Anotado. {NOTHING_CHANGED} Si quieres actuar, hazlo tú desde aquí:
              </p>
              <OptionList rec={accepted} onNavigate={props.onNavigate} />
            </div>
          )}
          {view.items.length === 0 ? (
            <EmptyState title={EMPTY_TEXT}>
              {view.coverage.some((c) => c.status === "missing-data")
                ? "Faltan datos para comprobarlo todo: entrena y mídete, y aquí verás qué conviene revisar."
                : view.hidden > 0
                  ? `No hay consejos nuevos. ${plural(view.hidden, "consejo queda oculto", "consejos quedan ocultos")} por tus decisiones.`
                  : "Ninguna regla detecta nada con tus datos actuales. No es una valoración de tu salud."}
            </EmptyState>
          ) : (
            <div className="rec-list">
              {view.items.map((r) => (
                <RecommendationCard key={r.key} rec={r} look={lookOf(r)} wu={wu} busy={busy} onDecide={decide} onNavigate={props.onNavigate} />
              ))}
            </div>
          )}
          <Fold summary="Qué comprobamos">
            <ul className="rec-coverage" aria-label="Estado de cada regla">
              {RULE_ORDER.map((id) => {
                const status = view.coverage.find((x) => x.rule_id === id)?.status ?? "missing-data";
                return (
                  <li key={id} data-status={status}>
                    <strong>{RULE_LABELS[id]}</strong>: {COVERAGE_LABELS[status]}. <span className="muted">{RULE_HINTS[id]}</span>
                  </li>
                );
              })}
            </ul>
            <p className="muted small">
              Con tus datos hasta el {fmtDay(view.computed_on)}.
              {view.hidden > 0 && ` ${plural(view.hidden, "consejo oculto", "consejos ocultos")} por tus decisiones.`}
            </p>
            <div className="actions">
              <button type="button" className="btn" onClick={() => setTab("feedback")}>
                Tus decisiones
              </button>
              <button type="button" className="btn" onClick={() => setTab("rules")}>
                Ajustar las reglas
              </button>
            </div>
          </Fold>
        </>
      )}
    </main>
  );
}
