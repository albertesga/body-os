import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { FullCopies } from "../../ipc/bindings/FullCopies";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { ExerciseMotion } from "../../shared/ExerciseMotion";
import { LoadedBar } from "../../shared/LoadedBar";
import { pictureOf } from "../../shared/pictures";
import { useFirstError } from "../../shared/useFirstError";
import { useHeadingFocus } from "../../shared/useHeadingFocus";
import { useLoad } from "../../shared/useLoad";
import type { Zone } from "../../shared/zones";
import { RestorePage } from "../copies/RestorePage";
import { emptyForm, STEPS, validateStep, type FieldErrors, type ProfileForm, type StepId } from "./form";
import { STEP_COMPONENTS } from "./steps";
import { useSaveProfile } from "./useSaveProfile";

/** What moves next to each question, one zone per step. */
const STAGE: Record<StepId, { exercise: string; zone: Zone }> = {
  profile: { exercise: "barbell-back-squat", zone: "legs" },
  equipment: { exercise: "barbell-overhead-press", zone: "push" },
  goals: { exercise: "pull-up", zone: "pull" },
  availability: { exercise: "hanging-knee-raise", zone: "core" },
};

/** The user's sessions, ready when the setup ends. Existing sessions are never touched, and
 * a failure leaves the profile saved: Today then offers to create the plan. */
async function createFirstPlan(today: string): Promise<void> {
  try {
    const plan = await api.getPlan();
    if (plan.routines.length === 0) await api.applyTrainingPlan(today);
  } catch {
    // Nothing to undo: the profile is saved and Today shows "Crear mi plan".
  }
}

export function OnboardingWizard({ today, onComplete, onRestored }: { today: string; onComplete: (p: UserProfile) => void; onRestored?: () => void }) {
  const [form, setForm] = useState<ProfileForm>(emptyForm);
  const [index, setIndex] = useState(0);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [banner, setBanner] = useState<string>();
  const { save, saving } = useSaveProfile();
  const [planning, setPlanning] = useState(false);
  const busy = saving || planning;
  const [copies, setCopies] = useState<FullCopies>();
  const library = useLoad(api.getExerciseLibrary);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);

  const step = STEPS[index]!;
  const StepBody = STEP_COMPONENTS[step.id];
  const isLast = index === STEPS.length - 1;
  const stage = STAGE[step.id];
  const shown = pictureOf([stage.exercise], byId).exercise;

  // Each question starts at its title, for the keyboard and for screen readers.
  const title = useHeadingFocus(step.id);
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    if (page.current) page.current.scrollTop = 0;
  }, [step.id]);
  useFirstError(page, errors);

  async function next() {
    const stepErrors = validateStep(step.id, form);
    setErrors(stepErrors);
    if (Object.keys(stepErrors).length > 0) return;
    if (!isLast) {
      setIndex(index + 1);
      return;
    }
    setBanner(undefined);
    const result = await save(form);
    if (result.ok) {
      setPlanning(true);
      await createFirstPlan(today);
      return onComplete(result.profile);
    }
    if (result.step) setIndex(STEPS.findIndex((s) => s.id === result.step));
    setErrors(result.errors);
    setBanner(result.message);
  }

  function back() {
    setErrors({});
    setIndex(Math.max(0, index - 1));
  }

  if (copies && onRestored)
    return (
      <RestorePage
        title="Volver a una copia"
        intro={<p>Si ya usabas Plan OS, elige el fichero de tu copia: tendrás aquí tus entrenos, tu semana, tus comidas y lo que has estudiado.</p>}
        info={copies}
        onRestored={onRestored}
        onBack={() => setCopies(undefined)}
      />
    );
  return (
    <main ref={page} className="onboarding split" data-zone={stage.zone}>
      <div className="stage">{shown && <ExerciseMotion key={shown.id} exercise={shown} />}</div>
      <form
        key={step.id}
        className="onboarding-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void next();
        }}
      >
        <header>
          <p className="brand">Plan OS</p>
          <LoadedBar label={`Paso ${index + 1} de ${STEPS.length}`} plates={STEPS.map((s, i) => ({ zone: STAGE[s.id].zone, done: i <= index }))} />
          <h1 ref={title} tabIndex={-1}>
            {step.question}
          </h1>
          <p>{step.subtitle}</p>
        </header>
        <StepBody form={form} errors={errors} onChange={setForm} byId={byId} />
        {banner && (
          <p className="banner banner-error" role="alert">
            {banner}
          </p>
        )}
        <footer className="onboarding-actions">
          {index === 0 && (
            <p className="muted small">
              Tus datos se guardan solo en este equipo.{" "}
              {onRestored && (
                <button type="button" className="btn-text" onClick={() => api.getFullCopies().then(setCopies, (e) => setBanner(errorMessage(e)))}>
                  Tengo una copia de Plan OS
                </button>
              )}
            </p>
          )}
          {index > 0 && (
            <button type="button" className="btn-text" onClick={back} disabled={busy}>
              Atrás
            </button>
          )}
          <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
            {isLast ? (planning ? "Creando tu plan…" : saving ? "Guardando…" : "Crear mi plan") : "Siguiente"}
          </button>
        </footer>
      </form>
    </main>
  );
}
