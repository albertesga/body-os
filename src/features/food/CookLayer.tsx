// Cooking, full screen: first what to take out, then one step at a time. Nothing is recorded
// unless "Me lo he comido" is pressed.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import { foodApi } from "../../ipc/foodApi";
import { Layer } from "../../shared/Layer";
import { useHeadingFocus } from "../../shared/useHeadingFocus";
import { useLoad } from "../../shared/useLoad";
import { formatDuration } from "../../shared/units";
import { DishStage } from "./DishStage";
import { Ingredients } from "./Ingredients";
import { servingsText } from "./labels";
import { useTimers } from "./timers";

/** A planned meal, or a recipe or a dish of the user that is not in the week. */
export type CookTarget = { kind: "meal"; id: number; name: string; eaten: boolean } | { kind: "recipe"; id: string; name: string } | { kind: "dish"; id: number; name: string };

const minuteOf = (d: Date) => d.getHours() * 60 + d.getMinutes();

/** Meal of the day whose hour is closest to now. */
function nearestSlot(times: string[], min: number): number {
  const far = times.map((t) => Math.abs(Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5)) - min));
  return Math.max(0, far.indexOf(Math.min(...far)));
}

export function CookLayer(props: { target: CookTarget; today: string; now?: () => number; onExit: () => void; onEaten: () => void; onOpenCredits: () => void }) {
  const { target, today } = props;
  const now = props.now ?? Date.now;
  const { kind, id } = target;
  const { data: r, error: loadError } = useLoad(useCallback(() => (kind === "meal" ? api.getMealRecipe(id) : kind === "dish" ? foodApi.getDishRecipe(id, 1) : api.getRecipe(id, null)), [kind, id]));
  /** 0 is what to take out; from 1 on, the steps. */
  const [step, setStep] = useState(0);
  const [out, setOut] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const timers = useTimers(now);
  /** The meal made for a recipe that was not in the week: a second try does not add another. */
  const planned = useRef<number>(undefined);
  const steps = r?.steps ?? [];
  const last = steps.length;
  const title = useHeadingFocus(String(step));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || (e.target as HTMLElement).closest?.("video, input")) return;
      if (e.key === "ArrowRight") setStep((s) => Math.min(last, s + 1));
      if (e.key === "ArrowLeft") setStep((s) => Math.max(0, s - 1));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [last]);

  const eat = async () => {
    setBusy(true);
    setError(undefined);
    try {
      let meal = target.kind === "meal" ? target.id : planned.current;
      if (meal === undefined && target.kind !== "meal") {
        const slots = (await api.getFoodState()).settings?.meals ?? [];
        const slot = nearestSlot(
          slots.map((m) => m.time),
          minuteOf(new Date(now())),
        );
        const place = { date: today, slot, servings: r?.servings ?? 1, start_min: null, replace_id: null };
        meal = (await (target.kind === "dish" ? foodApi.planDish({ ...place, dish_id: target.id }) : api.planRecipe({ ...place, recipe_id: target.id }))).id;
        planned.current = meal;
      }
      if (meal !== undefined) await api.logMeal(meal);
      props.onEaten();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  const eaten = target.kind === "meal" && target.eaten;
  const current = step > 0 ? steps[step - 1] : undefined;
  const running = steps.flatMap((s, i) => (s.timer_min !== null && i + 1 !== step ? [timers.view(i + 1, s.timer_min)] : [])).filter((t) => t.running || t.over);
  return (
    <Layer label={`Cocinar ${target.name}`} closeLabel="Salir sin registrar" onClose={props.onExit}>
      {!r ? (
        loadError ? (
          <div className="layer-form">
            <h1>{target.name}</h1>
            <p className="banner banner-error" role="alert">
              {loadError}
            </p>
          </div>
        ) : (
          <p className="loading">Cargando…</p>
        )
      ) : (
        <div className="split cook" data-module="food">
          <DishStage recipe={r} onOpenCredits={props.onOpenCredits} />
          <div className="split-info">
            {last > 0 && (
              <div className="cook-path" role="img" aria-label={step === 0 ? `${last} pasos` : `Paso ${step} de ${last}`}>
                {Array.from({ length: last + 1 }, (_, i) => (
                  <span key={i} data-done={i <= step || undefined} />
                ))}
              </div>
            )}
            {current ? (
              <>
                <h1 ref={title} tabIndex={-1} className="cook-count">
                  Paso {step} de {last}
                </h1>
                <p className="cook-step" aria-live="polite">
                  {current.text}
                </p>
                {current.timer_min !== null && <StepTimer view={timers.view(step, current.timer_min)} onPress={() => timers.press(step, current.timer_min!)} />}
              </>
            ) : (
              <>
                <header>
                  <h1 ref={title} tabIndex={-1}>
                    {r.name}
                  </h1>
                  <p className="lead">Saca esto, para {servingsText(r.servings)}.</p>
                </header>
                {r.suitability === "blocked" && (
                  <div className="banner banner-warn" role="note">
                    <p>No encaja con lo que comes:</p>
                    <ul>
                      {r.reasons.map((x) => (
                        <li key={x}>{x}</li>
                      ))}
                    </ul>
                  </div>
                )}
                {r.suitability === "needs_review" && (
                  <p className="banner banner-warn" role="note">
                    Lleva ingredientes que aún no has confirmado. Mira sus etiquetas antes de cocinar.
                  </p>
                )}
                <Ingredients list={r.ingredients} ticks={{ on: out, onChange: setOut }} />
                {last === 0 && <p className="muted">Esta comida no tiene pasos guardados.</p>}
              </>
            )}
            {running.map((t) => (
              <p key={t.step} className="cook-other" role={t.over ? "alert" : undefined}>
                <button type="button" className="link-text" onClick={() => setStep(t.step)}>
                  Paso {t.step}
                </button>
                : {t.over ? "se acabó el tiempo" : formatDuration(t.left)}
              </p>
            ))}
            {error && (
              <p className="banner banner-error" role="alert">
                {error}
              </p>
            )}
            <button type="button" className="btn-go" disabled={busy} onClick={() => (step < last ? setStep(step + 1) : eaten ? props.onExit() : void eat())}>
              {step < last ? (step === 0 ? "Empezar a cocinar" : "Siguiente") : eaten ? "Terminar" : "Me lo he comido"}
            </button>
            <div className="guided-exits">
              {step > 0 && (
                <button type="button" className="btn-text" onClick={() => setStep(step - 1)}>
                  Atrás
                </button>
              )}
              {step > 1 && (
                <button type="button" className="btn-text" onClick={() => setStep(0)}>
                  Ver ingredientes
                </button>
              )}
              {step === last && !eaten && (
                <button type="button" className="btn-text" onClick={props.onExit}>
                  Lo apunto luego
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </Layer>
  );
}

function StepTimer(props: { view: ReturnType<ReturnType<typeof useTimers>["view"]>; onPress: () => void }) {
  const { left, running, over, started } = props.view;
  return (
    <div className="cook-timer" data-over={over || undefined}>
      <span role="timer" aria-label="Temporizador">
        {formatDuration(left)}
      </span>
      {over && <strong role="alert">Se acabó el tiempo</strong>}
      <button type="button" className="btn" onClick={props.onPress}>
        {over ? "Reiniciar" : running ? "Pausar" : started ? "Seguir" : "Poner el temporizador"}
      </button>
    </div>
  );
}
