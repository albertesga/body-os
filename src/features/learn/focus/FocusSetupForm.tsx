// What to study, how long and in which parts. The proposal can be started as it is.
import { useCallback, useEffect, useMemo, useState } from "react";
import { errorMessage } from "../../../ipc/api";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { FocusPreviewStage } from "../../../ipc/bindings/learn/FocusPreviewStage";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import type { FocusSetup } from "../../../ipc/bindings/learn/FocusSetup";
import type { FocusStartInput } from "../../../ipc/bindings/learn/FocusStartInput";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";
import { domainLook } from "../labels";
import { Big } from "../session/Frame";
import { partName } from "./parts";

/** A card or a theme from which the session was asked for. */
export type FocusStart = { domainId: string; card?: { id: number; title: string } };

type Choice = { on: boolean; method: string | null; minutes: string };
/** Parts of the proposal: warming up, recalling, using it and looking back. */
const USUAL = ["warm_up", "retrieval", "application", "reflection"];

const proposal = (setup: FocusSetup): Record<string, Choice> =>
  Object.fromEntries(setup.stages.map((s) => [s.key, { on: USUAL.includes(s.key) && (!s.offersMethods || s.methods.length > 0), method: s.methods[0]?.key ?? null, minutes: "" }]));

const organization = () => tools.getOrganization();

export function FocusSetupForm(props: { state: LearnState; start?: FocusStart; onStarted: (s: FocusSessionDetail) => void }) {
  const domains = chosenDomains(props.state);
  const [domain, setDomain] = useState(props.start?.domainId ?? domains[0]?.id ?? "");
  const load = useLoad(useCallback(() => tools.getFocusSetup(domain), [domain]));
  const setup = load.data?.domainId === domain ? load.data : undefined;
  const pick = domains.length > 1 && (
    <fieldset className="q">
      <legend>Qué estudias</legend>
      <Picks label="Qué estudias" value={domain} onChange={setDomain} options={domains.map((d) => ({ id: d.id, label: d.name }))} />
    </fieldset>
  );
  if (!setup)
    return load.error ? (
      <div className="layer-form">
        <Problem text={load.error} />
      </div>
    ) : (
      <p className="loading">Cargando…</p>
    );
  return <Parts key={domain} setup={setup} card={props.start?.domainId === domain ? props.start.card : undefined} pick={pick} onStarted={props.onStarted} />;
}

function Parts(props: { setup: FocusSetup; card?: { id: number; title: string }; pick: React.ReactNode; onStarted: (s: FocusSessionDetail) => void }) {
  const { setup, card } = props;
  const [minutes, setMinutes] = useState(String(setup.defaultMinutes));
  /** "" is the whole theme, "card" the card it was asked from, and otherwise a topic. */
  const [scope, setScope] = useState(card ? "card" : "");
  const [objective, setObjective] = useState("");
  const [choices, setChoices] = useState(() => proposal(setup));
  const topics = (useLoad(organization).data?.topics ?? []).filter((t) => !t.archived && (t.domainId === null || t.domainId === setup.domainId));
  const { busy, error, act } = useAct();
  const total = Number(minutes);
  const change = (key: string, patch: Partial<Choice>) => setChoices({ ...choices, [key]: { ...choices[key]!, ...patch } });

  const input: FocusStartInput = useMemo(
    () => ({
      domainId: setup.domainId,
      origin: scope === "" ? "domain" : scope === "card" ? "card" : "topic",
      topicId: scope === "" || scope === "card" ? null : Number(scope),
      itemId: scope === "card" ? (card?.id ?? null) : null,
      objective,
      plannedMinutes: total,
      stages: setup.stages
        .filter((s) => choices[s.key]?.on)
        .map((s) => {
          const c = choices[s.key]!;
          return { stage: s.key, methodKey: s.offersMethods ? c.method : null, minutes: Number(c.minutes) > 0 ? Number(c.minutes) : null };
        }),
    }),
    [setup, scope, card, objective, total, choices],
  );
  const plan = usePreview(input);
  const start = () => act(() => tools.startFocus(input), props.onStarted);
  return (
    <form
      className="split"
      data-domain={domainLook(setup.domainId)}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void start();
      }}
    >
      <div className="stage word-stage">
        <Big>{Number.isFinite(total) && total > 0 ? `${total} minutos` : "Sesión a medida"}</Big>
        {plan.stages && <PartsBar stages={plan.stages} />}
      </div>
      <div className="split-info">
        <h1 className="ask">Sesión a medida</h1>
        {props.pick}
        <fieldset className="q">
          <legend>Cuánto tiempo</legend>
          <Picks label="Cuánto tiempo" value={minutes} onChange={setMinutes} options={setup.presetMinutes.map((m) => ({ id: String(m), label: `${m} min` }))} />
        </fieldset>
        <Problem text={error ?? plan.error} />
        <button type="submit" className="btn-go" disabled={busy || !plan.stages}>
          Empezar
        </button>
        <Fold summary="Elegir las partes, el tema y el tiempo" openWhen={plan.error}>
          <div className="mini-form">
            <ul className="rows parts">
              {setup.stages.map((s) => {
                const c = choices[s.key]!;
                return (
                  <li key={s.key}>
                    <label className="wk-check">
                      <input type="checkbox" checked={c.on} onChange={(e) => change(s.key, { on: e.target.checked })} />
                      {partName(s)}
                    </label>
                    <p className="muted">{s.description}</p>
                    {c.on && (
                      <div className="pair">
                        {s.methods.length > 1 && (
                          <label>
                            Actividad
                            <select aria-label={`Actividad de ${partName(s)}`} value={c.method ?? ""} onChange={(e) => change(s.key, { method: e.target.value })}>
                              {s.methods.map((m) => (
                                <option key={m.key} value={m.key}>
                                  {m.label}
                                </option>
                              ))}
                            </select>
                          </label>
                        )}
                        <label>
                          Minutos
                          <input
                            type="number"
                            min={1}
                            aria-label={`Minutos de ${partName(s)}`}
                            placeholder={String(plan.stages?.find((p) => p.stage === s.key)?.minutes ?? "")}
                            value={c.minutes}
                            onChange={(e) => change(s.key, { minutes: e.target.value })}
                          />
                        </label>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
            <div className="pair">
              <label>
                Sobre qué
                <select value={scope} onChange={(e) => setScope(e.target.value)}>
                  <option value="">Todo lo que tengo</option>
                  {card && <option value="card">La tarjeta «{card.title}»</option>}
                  {topics.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Minutos en total
                <input type="number" min={setup.minMinutes} max={setup.maxMinutes} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
              </label>
            </div>
            <label>
              Qué quieres conseguir (si quieres)
              <input value={objective} onChange={(e) => setObjective(e.target.value)} />
            </label>
          </div>
        </Fold>
      </div>
    </form>
  );
}

/** How the engine shares the minutes out, or why it can't start like that. */
function usePreview(input: FocusStartInput): { stages?: FocusPreviewStage[]; error?: string } {
  const [plan, setPlan] = useState<{ stages?: FocusPreviewStage[]; error?: string }>({});
  useEffect(() => {
    let live = true;
    // While a number is being written there is no need to ask for each digit.
    const t = setTimeout(() => {
      tools.previewFocus(input).then(
        (stages) => live && setPlan({ stages }),
        (e) => live && setPlan({ error: errorMessage(e) }),
      );
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [input]);
  return plan;
}

/** One part beside the other, as wide as its minutes. */
export function PartsBar({ stages }: { stages: FocusPreviewStage[] }) {
  return (
    <ol className="parts-bar" aria-label="Reparto del tiempo">
      {stages.map((s) => (
        <li key={s.position} style={{ flexGrow: s.minutes }}>
          <i />
          <b>{partName(s)}</b> {s.minutes} min
        </li>
      ))}
    </ol>
  );
}
