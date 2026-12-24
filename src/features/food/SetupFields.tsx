// The questions of the food module, shared by its setup and by Settings.
import { useId } from "react";
import type { ActivityLevel } from "../../ipc/bindings/ActivityLevel";
import type { Allergen } from "../../ipc/bindings/Allergen";
import type { MealTime } from "../../ipc/bindings/MealTime";
import { Fold } from "../../shared/Fold";
import { Chip, Group } from "../onboarding/steps";
import { ACTIVITY, ALLERGENS, COOKING_TIMES, GOALS, MAIN_GOALS, MAIN_PATTERNS, MAIN_TIMES, PATTERNS, roundText, withCurrent } from "./labels";
import type { SetupForm, Target } from "./setupForm";

type Props = { form: SetupForm; onChange: (patch: Partial<SetupForm>) => void };

export const NOT_MEDICAL =
  "Es una estimación con un margen de error grande, no una prescripción, y no sustituye a un profesional. Si estás embarazada o en lactancia, tienes una enfermedad o un trastorno de la conducta alimentaria, consulta a un profesional sanitario.";

export function GoalFields({ form, onChange, errors = {} }: Props & { errors?: { goal?: string; activity?: string } }) {
  return (
    <>
      <Group legend="Tu objetivo" error={errors.goal}>
        {withCurrent(MAIN_GOALS, form.goal).map((g) => (
          <Chip key={g} pressed={form.goal === g} hint={GOALS[g].hint} onClick={() => onChange({ goal: g, kcal: null, protein: null })}>
            {GOALS[g].label}
          </Chip>
        ))}
      </Group>
      <Group legend="¿Cuánto te mueves en un día normal?" error={errors.activity}>
        {(Object.keys(ACTIVITY) as ActivityLevel[]).map((a) => (
          <Chip key={a} pressed={form.activity === a} hint={ACTIVITY[a].hint} onClick={() => onChange({ activity: a, kcal: null, protein: null })}>
            {ACTIVITY[a].label}
          </Chip>
        ))}
      </Group>
    </>
  );
}

/** The daily target: suggested, editable and with its warnings in sight. */
export function TargetFields({ form, target, onChange }: { form: Pick<SetupForm, "kcal" | "protein">; target: Target; onChange: (patch: { kcal?: string; protein?: string }) => void }) {
  const id = useId();
  const { preview: p, error } = target;
  if (!p) return error ? <p className="banner banner-error" role="alert">{error}</p> : null;
  const field = (key: "kcal" | "protein", label: string, suggested: number) => (
    <div className="dial">
      <label htmlFor={`${id}-${key}`}>{label}</label>
      <input
        id={`${id}-${key}`}
        inputMode="numeric"
        value={form[key] ?? String(Math.round(suggested))}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? `${id}-error` : undefined}
        onChange={(e) => onChange({ [key]: e.target.value })}
      />
    </div>
  );
  return (
    <section className="target" aria-label="Tu objetivo diario">
      <div className="dials">
        {field("kcal", "kcal al día", p.suggested_kcal)}
        {field("protein", "g de proteína al día", p.suggested_protein_g)}
      </div>
      {error ? (
        <p id={`${id}-error`} className="banner banner-error" role="alert">
          {error}
        </p>
      ) : (
        <p>
          Con eso, unos {roundText(p.carbs_g)} g de hidratos y {roundText(p.fat_g)} g de grasa. Puedes cambiar las dos cantidades.
        </p>
      )}
      {p.warnings.map((w) => (
        <p key={w} className="banner banner-warn" role="status">
          {w}
        </p>
      ))}
      <p className="muted small">{NOT_MEDICAL}</p>
      <Fold summary="Cómo se ha calculado">
        <p>
          {p.method}. Para tu perfil sale entre {roundText(p.estimate_low_kcal)} y {roundText(p.estimate_high_kcal)} kcal al día. La edad, la altura y el peso son los de tu perfil, en Ajustes.
        </p>
      </Fold>
    </section>
  );
}

export function EatingFields({ form, onChange }: Props) {
  const toggle = (a: Allergen) => onChange({ allergens: form.allergens.includes(a) ? form.allergens.filter((x) => x !== a) : [...form.allergens, a] });
  return (
    <>
      <Group legend="Tu forma de comer">
        {withCurrent(MAIN_PATTERNS, form.pattern).map((p) => (
          <Chip key={p} pressed={form.pattern === p} onClick={() => onChange({ pattern: p })}>
            {PATTERNS[p]}
          </Chip>
        ))}
      </Group>
      <Group legend="Alergias e intolerancias">
        {(Object.keys(ALLERGENS) as Allergen[]).map((a) => (
          <Chip key={a} pressed={form.allergens.includes(a)} onClick={() => toggle(a)}>
            {ALLERGENS[a]}
          </Chip>
        ))}
      </Group>
      {(form.allergens.length > 0 || form.pattern !== "omnivore") && (
        <p className="banner banner-warn" role="status">
          Antes de proponerte recetas te pediremos que confirmes sus ingredientes. El envase del producto que compres manda siempre, también por trazas.
        </p>
      )}
    </>
  );
}

export function CookingFields({ form, onChange, schedules }: Props & { schedules: MealTime[][] }) {
  const id = useId();
  return (
    <>
      <Group legend="Comidas al día">
        {schedules.map((s) => (
          <Chip key={s.length} pressed={form.meals.length === s.length} label={`${s.length} comidas al día`} onClick={() => form.meals.length !== s.length && onChange({ meals: s })}>
            {s.length}
          </Chip>
        ))}
      </Group>
      <fieldset className="group">
        <legend>A qué hora</legend>
        <div className="meal-hours">
          {form.meals.map((m, i) => (
            <div key={`${i}-${m.name}`} className="wk-field">
              <label htmlFor={`${id}-${i}`}>{m.name}</label>
              <input id={`${id}-${i}`} type="time" value={m.time} onChange={(e) => onChange({ meals: form.meals.map((x, k) => (k === i ? { ...x, time: e.target.value } : x)) })} />
            </div>
          ))}
        </div>
      </fieldset>
      <Group legend="Tiempo para cocinar">
        {withCurrent(MAIN_TIMES, form.cooking).map((t) => (
          <Chip key={t} pressed={form.cooking === t} onClick={() => onChange({ cooking: t })}>
            {COOKING_TIMES[t]}
          </Chip>
        ))}
      </Group>
      <label className="wk-check">
        <input type="checkbox" checked={form.repeat} onChange={(e) => onChange({ repeat: e.target.checked })} />
        Puedo repetir plato en la semana
      </label>
    </>
  );
}
