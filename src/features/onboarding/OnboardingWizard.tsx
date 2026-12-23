import { useState } from "react";
import { api } from "../../ipc/api";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { emptyForm, STEPS, validateStep, type FieldErrors, type ProfileForm } from "./form";
import { STEP_COMPONENTS } from "./steps";
import { useSaveProfile } from "./useSaveProfile";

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

export function OnboardingWizard({ today, onComplete }: { today: string; onComplete: (p: UserProfile) => void }) {
  const [form, setForm] = useState<ProfileForm>(emptyForm);
  const [index, setIndex] = useState(0);
  const [errors, setErrors] = useState<FieldErrors>({});
  const [banner, setBanner] = useState<string>();
  const { save, saving } = useSaveProfile();
  const [planning, setPlanning] = useState(false);
  const busy = saving || planning;

  const step = STEPS[index]!;
  const StepBody = STEP_COMPONENTS[step.id];
  const isLast = index === STEPS.length - 1;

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

  return (
    <main className="onboarding">
      <div className="onboarding-card">
        <header className="onboarding-head">
          <p className="brand">Body OS</p>
          <ol className="stepper" aria-label="Pasos">
            {STEPS.map((s, i) => (
              <li key={s.id} aria-current={i === index ? "step" : undefined} data-done={i < index || undefined}>
                <span className="stepper-dot">{i + 1}</span>
                <span className="stepper-label">{s.title}</span>
              </li>
            ))}
          </ol>
          <h1>{step.title}</h1>
          <p className="muted">{step.subtitle}</p>
        </header>

        <form
          className="onboarding-body"
          noValidate
          onSubmit={(e) => {
            e.preventDefault();
            void next();
          }}
        >
          <StepBody form={form} errors={errors} onChange={setForm} />
          {banner && (
            <p className="banner banner-error" role="alert">
              {banner}
            </p>
          )}
          <footer className="onboarding-actions">
            <button type="button" className="btn btn-ghost" onClick={back} disabled={index === 0 || busy}>
              Atrás
            </button>
            <span className="muted">
              Paso {index + 1} de {STEPS.length}
            </span>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              {isLast ? (planning ? "Creando tu plan…" : saving ? "Guardando…" : "Crear mi plan") : "Siguiente"}
            </button>
          </footer>
        </form>
        <p className="privacy-note">Tus datos se guardan solo en este equipo.</p>
      </div>
    </main>
  );
}
