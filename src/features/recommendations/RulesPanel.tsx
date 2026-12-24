import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { RecommendationSettings } from "../../ipc/bindings/RecommendationSettings";
import type { RecommendationsView } from "../../ipc/bindings/RecommendationsView";
import { ORIGIN_LABELS, PARAM_LABELS, RULE_HINTS, RULE_LABELS, RULE_ORDER, paramValue } from "./labels";

type Key = keyof RecommendationSettings;

// Thresholds with their default, range and origin. Rust validates the ranges again and
// rejects anything outside them; a change applies to the next computation only.
export function RulesPanel(props: { view: RecommendationsView; onSaved: () => void }) {
  const [values, setValues] = useState<Record<string, string>>(() =>
    Object.fromEntries(Object.entries(props.view.settings).map(([k, v]) => [k, String(v)])),
  );
  const [targets, setTargets] = useState<Record<string, string>>(() =>
    Object.fromEntries(props.view.volume_targets.map((t) => [t.group_id, String(t.weekly_direct_sets)])),
  );
  const [catalog, setCatalog] = useState<AnatomyCatalog>();
  const [msg, setMsg] = useState<{ ok: boolean; text: string }>();

  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, (e) => setMsg({ ok: false, text: errorMessage(e) }));
  }, []);

  async function saveSettings() {
    const next = { ...props.view.settings };
    for (const spec of props.view.specs) {
      const n = Number(values[spec.id]);
      if (!Number.isInteger(n)) {
        setMsg({ ok: false, text: `${PARAM_LABELS[spec.id] ?? spec.id}: escribe un número entero.` });
        return;
      }
      next[spec.id as Key] = n;
    }
    try {
      await api.saveRecommendationSettings(next);
      setMsg({ ok: true, text: "Umbrales guardados. Se aplican al siguiente cálculo; tus decisiones guardadas no cambian." });
      props.onSaved();
    } catch (e) {
      setMsg({ ok: false, text: errorMessage(e) });
    }
  }

  async function saveTargets() {
    if (!catalog) return;
    const input = [];
    for (const g of catalog.groups) {
      const raw = (targets[g.id] ?? "").trim();
      const had = props.view.volume_targets.some((t) => t.group_id === g.id);
      if (raw === "") {
        if (had) input.push({ group_id: g.id, weekly_direct_sets: null });
        continue;
      }
      const n = Number(raw);
      if (!Number.isInteger(n)) {
        setMsg({ ok: false, text: `${g.name.es}: escribe un número entero de series.` });
        return;
      }
      input.push({ group_id: g.id, weekly_direct_sets: n });
    }
    try {
      await api.saveVolumeTargets(input);
      setMsg({ ok: true, text: "Objetivos semanales guardados." });
      props.onSaved();
    } catch (e) {
      setMsg({ ok: false, text: errorMessage(e) });
    }
  }

  const specsOf = (rule: string | null) => props.view.specs.filter((s) => s.rule === rule);

  return (
    <div className="recs-rules">
      {msg && (
        <p className={`banner ${msg.ok ? "banner-ok" : "banner-error"}`} role={msg.ok ? "status" : "alert"}>
          {msg.text}
        </p>
      )}
      <section aria-label="Umbrales">
        <h2 className="recs-sub">Umbrales</h2>
        <p className="muted small">
          Los valores sin fuente están rotulados como criterio de producto: son configurables y se revisarán con el uso.
        </p>
        <div className="rec-rule-grid">
          {[...RULE_ORDER, null].map((rule) => (
            <fieldset key={rule ?? "decisions"} className="rec-rule">
              <legend>{rule ? RULE_LABELS[rule] : "Decisiones"}</legend>
              <p className="muted small">{rule ? RULE_HINTS[rule] : "Cuánto tiempo se oculta un consejo al decir «Ahora no», si sus datos no cambian."}</p>
              {specsOf(rule).map((s) => (
                <div key={s.id} className="field small">
                  <label htmlFor={`rec-param-${s.id}`}>{PARAM_LABELS[s.id] ?? s.id}</label>
                  <input
                    id={`rec-param-${s.id}`}
                    aria-describedby={`rec-param-${s.id}-hint`}
                    type="number"
                    inputMode="numeric"
                    min={s.min}
                    max={s.max}
                    step={1}
                    value={values[s.id] ?? ""}
                    onChange={(e) => setValues({ ...values, [s.id]: e.target.value })}
                  />
                  <span id={`rec-param-${s.id}-hint`} className="muted">
                    Por defecto {paramValue(s.default, s.unit)} · rango {s.min}–{s.max} · {ORIGIN_LABELS[s.origin]}
                  </span>
                </div>
              ))}
            </fieldset>
          ))}
        </div>
        <button type="button" className="btn btn-primary" onClick={() => void saveSettings()}>
          Guardar umbrales
        </button>
      </section>

      <section aria-label="Objetivos semanales por grupo">
        <h2 className="recs-sub">Objetivos semanales por grupo muscular</h2>
        <p className="muted small">
          Series directas por semana (1–40). Si un grupo no tiene objetivo, la regla de volumen compara con las series planificadas. Déjalo vacío para no
          fijar objetivo. Es tu referencia: la app no añade series por sí misma.
        </p>
        {!catalog ? (
          <p className="loading">Cargando…</p>
        ) : (
          <div className="rec-targets">
            {catalog.groups.map((g) => (
              <label key={g.id} className="field small">
                <span>{g.name.es}</span>
                <input
                  type="number"
                  inputMode="numeric"
                  min={1}
                  max={40}
                  step={1}
                  placeholder="Sin objetivo"
                  value={targets[g.id] ?? ""}
                  onChange={(e) => setTargets({ ...targets, [g.id]: e.target.value })}
                />
              </label>
            ))}
          </div>
        )}
        <button type="button" className="btn btn-primary" disabled={!catalog} onClick={() => void saveTargets()}>
          Guardar objetivos
        </button>
      </section>
    </div>
  );
}
