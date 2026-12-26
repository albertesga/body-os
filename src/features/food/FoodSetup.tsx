// Setup of the food module: three questions, or the data of Food OS when it is on this
// computer. Nothing is saved until the end.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { FoodState } from "../../ipc/bindings/FoodState";
import { useHeadingFocus } from "../../shared/useHeadingFocus";
import { DishPhoto } from "./DishPhoto";
import { CookingFields, EatingFields, GoalFields, TargetFields } from "./SetupFields";
import { emptySetup, setupInput, useTarget, type SetupForm } from "./setupForm";

const STEPS = [
  { title: "¿Qué quieres conseguir?", photo: "salmon-poke-bowl.jpg" },
  { title: "¿Hay algo que no comas?", photo: "minestrone.jpg" },
  { title: "¿Cómo comes y cocinas?", photo: "chicken-fajitas-plate.jpg" },
];
/** Step of each field that Rust can reject. */
const STEP_OF: Record<string, number> = { energy_kcal: 0, protein_g: 0, meal_times: 2 };

/** One question per screen, with a dish on the left. With nothing to fill in, `near` puts the
 * buttons right after the text and not at the foot of the window. */
export function SetupPage(props: { step: string; title: string; photo: string; lead?: string; footer: ReactNode; near?: boolean; children?: ReactNode; onSubmit?: () => void }) {
  const title = useHeadingFocus(props.step);
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    if (page.current) page.current.scrollTop = 0;
  }, [props.step]);
  return (
    <main ref={page} className="onboarding split" data-module="food">
      <div className="stage dish-stage">
        <DishPhoto file={props.photo} name="Comida" eager />
      </div>
      <form
        className="onboarding-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          props.onSubmit?.();
        }}
      >
        <header>
          <h1 ref={title} tabIndex={-1}>
            {props.title}
          </h1>
          {props.lead && <p>{props.lead}</p>}
        </header>
        {props.children}
        <footer className="onboarding-actions" data-near={props.near || undefined}>
          {props.footer}
        </footer>
      </form>
    </main>
  );
}

export function FoodSetup(props: { state: FoodState; onDone: (adopted: boolean) => void }) {
  const { state } = props;
  const [asking, setAsking] = useState(!state.adoptable);
  const [form, setForm] = useState<SetupForm>(() => emptySetup(state.schedules));
  const [step, setStep] = useState(0);
  const [errors, setErrors] = useState<{ goal?: string; activity?: string }>({});
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const target = useTarget(form);
  const change = (patch: Partial<SetupForm>) => {
    setForm((f) => ({ ...f, ...patch }));
    setErrors({});
  };
  const problem = error && (
    <p className="banner banner-error" role="alert">
      {error}
    </p>
  );

  const adopt = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await api.adoptFoodData();
      props.onDone(true);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  const next = async () => {
    setError(undefined);
    if (step === 0) {
      const missing = { goal: form.goal ? undefined : "Elige uno.", activity: form.activity ? undefined : "Elige una opción." };
      setErrors(missing);
      if (missing.goal || missing.activity || target.energy === null) return;
    }
    if (step < STEPS.length - 1) return setStep(step + 1);
    const input = setupInput(form, target.energy, target.protein);
    if (!input) return setStep(0);
    setBusy(true);
    try {
      await api.completeFoodSetup(input);
      props.onDone(false);
    } catch (e) {
      setError(errorMessage(e));
      if (isAppError(e)) setStep(STEP_OF[e.field ?? ""] ?? step);
      setBusy(false);
    }
  };

  if (!asking)
    return (
      <SetupPage
        step="adopt"
        title="¿Traemos lo que tienes en Food OS?"
        photo="greek-salad-chickpeas.jpg"
        lead="Copiamos tu objetivo, tus preferencias, tus comidas y tus registros. Food OS se queda como está."
        near
        onSubmit={() => void adopt()}
        footer={
          <>
            <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
              {busy ? "Copiando…" : "Traer mis datos de Food OS"}
            </button>
            <button type="button" className="btn-text" disabled={busy} onClick={() => (setError(undefined), setAsking(true))}>
              Empezar de cero
            </button>
          </>
        }
      >
        {problem}
      </SetupPage>
    );
  const { title, photo } = STEPS[step]!;
  const last = step === STEPS.length - 1;
  return (
    <SetupPage
      step={`step-${step}`}
      title={title}
      photo={photo}
      lead={`Paso ${step + 1} de ${STEPS.length}`}
      onSubmit={() => void next()}
      footer={
        <>
          {step === 0 && <p className="muted small">Tus datos se guardan solo en este equipo.</p>}
          {(step > 0 || state.adoptable) && (
            <button type="button" className="btn-text" disabled={busy} onClick={() => (setError(undefined), step > 0 ? setStep(step - 1) : setAsking(false))}>
              Atrás
            </button>
          )}
          <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
            {last ? (busy ? "Guardando…" : "Guardar") : "Siguiente"}
          </button>
        </>
      }
    >
      <div className="stack">
        {step === 0 && (
          <>
            <GoalFields form={form} errors={errors} onChange={change} />
            <TargetFields form={form} target={target} onChange={change} />
          </>
        )}
        {step === 1 && <EatingFields form={form} onChange={change} />}
        {step === 2 && <CookingFields form={form} onChange={change} schedules={state.schedules} />}
      </div>
      {problem}
    </SetupPage>
  );
}
