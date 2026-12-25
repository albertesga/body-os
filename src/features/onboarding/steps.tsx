// The four profile sections, shared by the onboarding wizard and Settings. Goals and
// equipment are picked on illustrated tiles; optional data stays folded.
import { useId, type ReactNode } from "react";
import type { GoalId } from "../../ipc/bindings/GoalId";
import type { Sex } from "../../ipc/bindings/Sex";
import {
  EQUIPMENT_OPTIONS,
  EXPERIENCE_OPTIONS,
  GOAL_OPTIONS,
  SEX_LABELS,
  WEEKDAY_OPTIONS,
} from "../../shared/labels";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import { EQUIPMENT_PICTURE, GOAL_PICTURE, pictureOf, type ById } from "../../shared/pictures";
import { parseDecimal, toggle, toggleGoal, type FieldErrors, type ProfileForm, type StepId } from "./form";

export type StepProps = {
  form: ProfileForm;
  errors: FieldErrors;
  onChange: (next: ProfileForm) => void;
  /** Library, to draw the options. Without it they show only their name. */
  byId?: ById;
};

function FieldError({ id, message }: { id: string; message?: string }) {
  if (!message) return null;
  return (
    <p id={id} className="field-error" role="alert">
      {message}
    </p>
  );
}

function TextField(props: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  error?: string;
  unit?: string;
  optional?: boolean;
  inputMode?: "text" | "numeric" | "decimal";
  autoFocus?: boolean;
}) {
  const id = useId();
  const errId = `${id}-err`;
  return (
    <div className="field">
      <label htmlFor={id}>
        {props.label}
        {props.optional && <span className="optional"> (opcional)</span>}
      </label>
      <div className="input-wrap">
        <input
          id={id}
          value={props.value}
          inputMode={props.inputMode ?? "text"}
          autoFocus={props.autoFocus}
          aria-invalid={props.error ? true : undefined}
          aria-describedby={props.error ? errId : undefined}
          onChange={(e) => props.onChange(e.target.value)}
        />
        {props.unit && <span className="unit">{props.unit}</span>}
      </div>
      <FieldError id={errId} message={props.error} />
    </div>
  );
}

export function Chip(props: { pressed: boolean; onClick: () => void; children: ReactNode; hint?: string; label?: string }) {
  return (
    <button
      type="button"
      className="chip"
      aria-pressed={props.pressed}
      aria-label={props.label}
      onClick={props.onClick}
    >
      <span className="chip-label">{props.children}</span>
      {props.hint && <span className="chip-hint">{props.hint}</span>}
    </button>
  );
}

/** Option with a picture: grey until it is picked, then in the colour of its zone. */
function Pick(props: { pressed: boolean; onClick: () => void; label: string; art: string; byId?: ById }) {
  const look = pictureOf([props.art], props.byId);
  return (
    <button type="button" className="pick" data-zone={look.zone} aria-pressed={props.pressed} onClick={props.onClick}>
      {look.exercise && <ExerciseArt exercise={look.exercise} decorative />}
      <span>{props.label}</span>
    </button>
  );
}

export function Group(props: { legend: string; error?: string; children: ReactNode; optional?: boolean; picks?: boolean }) {
  const id = useId();
  return (
    <fieldset className="group" aria-describedby={props.error ? id : undefined}>
      <legend>
        {props.legend}
        {props.optional && <span className="optional"> (opcional)</span>}
      </legend>
      <div className={props.picks ? "picks" : "chips"}>{props.children}</div>
      <FieldError id={id} message={props.error} />
    </fieldset>
  );
}

export function ProfileStep({ form, errors, onChange }: StepProps) {
  const set = (patch: Partial<ProfileForm>) => onChange({ ...form, ...patch });
  return (
    <div className="stack">
      <div className="step-grid">
        <TextField label="Nombre" value={form.displayName} error={errors.displayName} autoFocus onChange={(v) => set({ displayName: v })} />
        <TextField label="Edad" unit="años" inputMode="numeric" value={form.age} error={errors.age} onChange={(v) => set({ age: v })} />
        <TextField label="Altura" unit="cm" inputMode="decimal" value={form.heightCm} error={errors.heightCm} onChange={(v) => set({ heightCm: v })} />
        <TextField label="Peso" unit="kg" inputMode="decimal" value={form.weightKg} error={errors.weightKg} onChange={(v) => set({ weightKg: v })} />
      </div>
      <Group legend="¿Cuánto llevas entrenando?" error={errors.experience}>
        {EXPERIENCE_OPTIONS.map((o) => (
          <Chip key={o.id} pressed={form.experience === o.id} hint={o.hint} onClick={() => set({ experience: o.id })}>
            {o.label}
          </Chip>
        ))}
      </Group>
      <Fold summary="Añadir cintura y sexo (opcional)" openWhen={errors.waistCm ? errors : undefined}>
        <div className="step-grid">
          <TextField label="Perímetro de cintura" unit="cm" optional inputMode="decimal" value={form.waistCm} error={errors.waistCm} onChange={(v) => set({ waistCm: v })} />
          <Group legend="Sexo" optional>
            {(Object.keys(SEX_LABELS) as Sex[]).map((s) => (
              <Chip key={s} pressed={form.sex === s} onClick={() => set({ sex: form.sex === s ? "" : s })}>
                {SEX_LABELS[s]}
              </Chip>
            ))}
          </Group>
        </div>
      </Fold>
    </div>
  );
}

export function EquipmentStep({ form, errors, onChange, byId }: StepProps) {
  return (
    <Group legend="Tu material" error={errors.equipment} picks>
      {EQUIPMENT_OPTIONS.map((o) => (
        <Pick
          key={o.id}
          label={o.label}
          art={EQUIPMENT_PICTURE[o.id]}
          byId={byId}
          pressed={form.equipment.includes(o.id)}
          onClick={() => onChange({ ...form, equipment: toggle(form.equipment, o.id) })}
        />
      ))}
    </Group>
  );
}

export function GoalsStep({ form, errors, onChange, byId }: StepProps) {
  const setPrimary = (g: GoalId) => onChange({ ...form, primaryGoal: g });
  return (
    <div className="stack">
      <Group legend="Tus objetivos" error={errors.goals} picks>
        {GOAL_OPTIONS.map((o) => (
          <Pick key={o.id} label={o.label} art={GOAL_PICTURE[o.id]} byId={byId} pressed={form.goals.includes(o.id)} onClick={() => onChange(toggleGoal(form, o.id))} />
        ))}
      </Group>
      {form.goals.length > 1 || (form.goals.length === 1 && form.primaryGoal === "") ? (
        <fieldset className="group">
          <legend>¿Cuál es el principal?</legend>
          <div className="radios" role="radiogroup" aria-label="Objetivo principal">
            {GOAL_OPTIONS.filter((o) => form.goals.includes(o.id)).map((o) => (
              <label key={o.id} className="radio">
                <input type="radio" name="primary-goal" checked={form.primaryGoal === o.id} onChange={() => setPrimary(o.id)} />
                <span>{o.label}</span>
              </label>
            ))}
          </div>
          <FieldError id="primary-goal-error" message={errors.primaryGoal} />
        </fieldset>
      ) : null}
    </div>
  );
}

const DURATIONS = [30, 45, 60, 75, 90];

export function AvailabilityStep({ form, errors, onChange }: StepProps) {
  const set = (patch: Partial<ProfileForm>) => onChange({ ...form, ...patch });
  // A longer session than the maximum raises the maximum, which is folded: no hidden error.
  const pick = (min: number) => set({ preferredMin: String(min), ...(parseDecimal(form.maxMin) < min ? { maxMin: String(min) } : {}) });
  const wrong = errors.preferredMin || errors.maxMin;
  return (
    <div className="stack">
      <Group legend="Días disponibles" error={errors.days}>
        <div className="days">
          {WEEKDAY_OPTIONS.map((d) => (
            <button key={d.id} type="button" className="day-pick" aria-label={d.label} aria-pressed={form.days.includes(d.id)} onClick={() => set({ days: toggle(form.days, d.id) })}>
              {d.short}
            </button>
          ))}
        </div>
      </Group>
      <p className="muted">
        {form.days.length} {form.days.length === 1 ? "día" : "días"} por semana
      </p>
      <fieldset className="choice">
        <legend>¿Cuánto tiempo por sesión?</legend>
        <div className="choice-row">
          {DURATIONS.map((m) => (
            <button key={m} type="button" aria-pressed={parseDecimal(form.preferredMin) === m} onClick={() => pick(m)}>
              {m} min
            </button>
          ))}
        </div>
      </fieldset>
      <Fold summary={`Otra duración o el máximo (ahora, ${form.maxMin || "sin"} min)`} openWhen={wrong ? errors : undefined}>
        <div className="step-grid">
          <TextField label="Duración preferida de la sesión" unit="min" inputMode="numeric" value={form.preferredMin} error={errors.preferredMin} onChange={(v) => set({ preferredMin: v })} />
          <TextField label="Duración máxima por sesión" unit="min" inputMode="numeric" value={form.maxMin} error={errors.maxMin} onChange={(v) => set({ maxMin: v })} />
        </div>
      </Fold>
    </div>
  );
}

export const STEP_COMPONENTS: Record<StepId, (p: StepProps) => ReactNode> = {
  profile: ProfileStep,
  equipment: EquipmentStep,
  goals: GoalsStep,
  availability: AvailabilityStep,
};
