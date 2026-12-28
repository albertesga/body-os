// The same thing on several days at once: a padel match or an island of any theme.
import { useRef, useState, type ReactNode } from "react";
import { api, errorMessage, isAppError } from "../../../ipc/api";
import type { AppError } from "../../../ipc/bindings/AppError";
import type { PlanTheme } from "../../../ipc/bindings/PlanTheme";
import { addDays, dayLabel, hourText, parseHour, weekdayName } from "../../../shared/dates";
import { useFirstError } from "../../../shared/useFirstError";
import { WORKSHOP_MINUTES } from "../../learn/labels";
import { Field, FieldError, invalidProps } from "../Field";
import { colorVars } from "../palette";
import { newThemeColor, readyThemes } from "../readyThemes";
import { suggestedTheme, type Added, type Suggestion } from "./prep";

type Change = <T>(job: () => Promise<T>) => Promise<T>;
type Common = { monday: string; today: string; change: Change; onAdded: (days: number, at?: Added) => void };
type Slot = { date: string; start_min: number | null; duration_min: number };

const toError = (e: unknown): AppError => (isAppError(e) ? e : { kind: "internal", field: null, message: errorMessage(e) });

/** Days, hour and length, and saving them one by one: a day already saved is unticked, so
 * trying again after a failure repeats nothing. */
function DaysForm(
  props: Common & {
    label: string;
    hour: string;
    minutes: number;
    /** Fields that go before the days. */
    before?: (error: AppError | undefined) => ReactNode;
    after?: (error: AppError | undefined) => ReactNode;
    fields: string[];
    hourOptional?: boolean;
    submit: string;
    /** Runs once, before the first day. */
    prepare?: () => Promise<number>;
    save: (slot: Slot, prepared: number | undefined) => Promise<unknown>;
    /** Every day asked for is saved: what was typed is no longer needed. */
    onComplete?: () => void;
  },
) {
  const { monday, today } = props;
  const [days, setDays] = useState<string[]>([]);
  const [hour, setHour] = useState(props.hour);
  const [minutes, setMinutes] = useState(String(props.minutes));
  const [error, setError] = useState<AppError>();
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  useFirstError(form, error);
  const fail = (field: string, message: string) => setError({ kind: "validation", field, message });

  const submit = async () => {
    // A half-typed hour reads as empty: the browser is the one that knows.
    const start = parseHour(hour);
    const half = form.current?.querySelector<HTMLInputElement>('input[type="time"]')?.validity.badInput;
    const length = Number(minutes);
    if (days.length === 0) return fail("days", "Elige al menos un día.");
    if (start === null && (half || !props.hourOptional)) return fail("start_min", props.hourOptional ? "Completa la hora o déjala vacía." : "Escribe la hora de inicio.");
    if (!Number.isInteger(length) || length < 15) return fail("duration_min", "Escribe los minutos con un número entero, desde 15.");
    setBusy(true);
    setError(undefined);
    let complete = false;
    const saved: string[] = [];
    try {
      await props.change(async () => {
        const prepared = await props.prepare?.();
        for (const date of [...days].sort()) {
          await props.save({ date, start_min: start, duration_min: length }, prepared);
          saved.push(date);
          setDays((d) => d.filter((x) => x !== date));
        }
        complete = true;
      });
    } catch (e) {
      setError(toError(e));
    }
    setBusy(false);
    if (complete) props.onComplete?.();
    const [first] = saved;
    if (first) props.onAdded(saved.length, start === null ? undefined : { date: first, start_min: start });
  };

  const known = ["days", "start_min", "duration_min", ...props.fields];
  return (
    <form
      ref={form}
      className="prep-form"
      aria-label={props.label}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        if (!busy) void submit();
      }}
    >
      {props.before?.(error)}
      <fieldset className="prep-days">
        <legend>Días</legend>
        <div>
          {Array.from({ length: 7 }, (_, i) => addDays(monday, i)).map((d) => (
            <label key={d}>
              <input
                type="checkbox"
                aria-label={dayLabel(d)}
                disabled={d < today}
                checked={days.includes(d)}
                onChange={(e) => setDays(e.target.checked ? [...days, d] : days.filter((x) => x !== d))}
                {...(d < today ? {} : invalidProps(error, "days"))}
              />
              <span>{weekdayName(d).slice(0, 3)}</span>
              <b>{Number(d.slice(8))}</b>
            </label>
          ))}
        </div>
        <FieldError field="days" error={error} />
      </fieldset>
      <div className="wk-two">
        <Field label={props.hourOptional ? "Hora (si la sabes)" : "Empieza"} field="start_min" error={error}>
          <input type="time" value={hour} onChange={(e) => setHour(e.target.value)} {...invalidProps(error, "start_min")} />
        </Field>
        <Field label="Minutos" field="duration_min" error={error}>
          <input type="number" min={15} step={5} value={minutes} onChange={(e) => setMinutes(e.target.value)} {...invalidProps(error, "duration_min")} />
        </Field>
      </div>
      {props.after?.(error)}
      {error && !known.includes(error.field ?? "") && (
        <p className="banner banner-error" role="alert">
          {error.message}
        </p>
      )}
      <button type="submit" className="btn btn-primary" disabled={busy}>
        {props.submit}
      </button>
    </form>
  );
}

const USUAL_MATCH = 90;

export function PadelForm(props: Common) {
  const [opponents, setOpponents] = useState("");
  return (
    <DaysForm
      {...props}
      label="Añadir pádel"
      hour=""
      hourOptional
      minutes={USUAL_MATCH}
      submit="Añadir partido"
      fields={["opponents"]}
      after={(error) => (
        <Field label="Rivales (opcional)" field="opponents" error={error}>
          <input value={opponents} maxLength={120} onChange={(e) => setOpponents(e.target.value)} {...invalidProps(error, "opponents")} />
        </Field>
      )}
      save={(slot) => api.savePadelMatch({ calendar_entry_id: null, ...slot, opponents: opponents.trim() || null, description: null, result: null }, props.today)}
      onComplete={() => setOpponents("")}
    />
  );
}

const USUAL_ISLAND = 45;
const USUAL_HOUR = 20 * 60;

const USUAL_WORKSHOP = 20 * 60;

/** Sessions of an hour of the domains learnt by doing. What each one brings is known when it
 * starts: the next one of the path. */
export function WorkshopForm(props: Common & { domain: { id: string; name: string } }) {
  const { id } = props.domain;
  return (
    <DaysForm
      {...props}
      label={`Añadir ${props.domain.name}`}
      hour={hourText(USUAL_WORKSHOP)}
      minutes={WORKSHOP_MINUTES}
      submit="Añadir a la semana"
      fields={[]}
      save={(slot) => api.saveStudyBlock({ id: null, domain_id: id, ...slot })}
    />
  );
}

export function OwnForm(props: Common & { suggestions: Suggestion[]; themes: PlanTheme[]; defaultTheme: number | undefined }) {
  const [name, setName] = useState("");
  /** Id of a theme, or the name of one that does not exist yet. */
  const [picked, setPicked] = useState<number | string>();
  /** Name of the theme that the last suggestion would create. */
  const [fresh, setFresh] = useState<string>();
  const ready = readyThemes(props.themes);
  const active = props.themes.filter((t) => !t.archived);
  // The one picked can be archived later on, from the review.
  // And one to create can exist by now, made in the panel of an island.
  const made = typeof picked === "string" ? props.themes.find((t) => t.name.toLowerCase() === picked.toLowerCase()) : undefined;
  const chosen = made?.id ?? picked;
  const theme = typeof chosen === "string" || active.some((t) => t.id === chosen) ? chosen : props.defaultTheme;
  const createTheme = async (title: string) => {
    const t = await api.saveTheme({ id: null, name: title, color: newThemeColor(title, props.themes), weekly_goal_min: null });
    // It exists from now on, even if what follows fails.
    setPicked(t.id);
    setFresh(undefined);
    return t.id;
  };
  return (
    <DaysForm
      {...props}
      label="Añadir lo tuyo"
      hour={hourText(USUAL_HOUR)}
      minutes={USUAL_ISLAND}
      submit="Añadir a la semana"
      fields={["title", "name", "theme_id"]}
      before={(error) => (
        <>
          <div className="prep-ideas" role="group" aria-label="Sugerencias">
            {props.suggestions.map((s) => (
              <button
                key={s.name}
                type="button"
                aria-pressed={name === s.name}
                onClick={() => {
                  const t = suggestedTheme(s, props.themes);
                  setName(s.name);
                  setPicked(t);
                  setFresh(typeof t === "string" ? t : undefined);
                }}
              >
                {s.name}
              </button>
            ))}
          </div>
          <Field label="Nombre" field="title" error={error}>
            <input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} {...invalidProps(error, "title")} />
          </Field>
          <fieldset className="wk-themes">
            <legend>Tema</legend>
            {active.map((t) => (
              <label key={t.id} style={colorVars(t.color)}>
                <input type="radio" name="prep-theme" checked={theme === t.id} onChange={() => setPicked(t.id)} />
                {t.name}
              </label>
            ))}
            {ready.map((t) => (
              <label key={t.name} style={colorVars(t.color)}>
                <input type="radio" name="prep-theme" checked={theme === t.name} onChange={() => setPicked(t.name)} />
                {t.name}
              </label>
            ))}
            {fresh && ![...ready, ...props.themes].some((t) => t.name.toLowerCase() === fresh.toLowerCase()) && (
              <label style={colorVars(newThemeColor(fresh, props.themes))}>
                <input type="radio" name="prep-theme" checked={theme === fresh} onChange={() => setPicked(fresh)} />
                {fresh} (nuevo)
              </label>
            )}
            <FieldError field="theme_id" error={error} />
            <FieldError field="name" error={error} />
          </fieldset>
        </>
      )}
      prepare={async () => {
        if (!name.trim()) throw { kind: "validation", field: "title", message: "Escribe un nombre." } satisfies AppError;
        if (theme === undefined) throw { kind: "validation", field: "theme_id", message: "Elige un tema." } satisfies AppError;
        return typeof theme === "string" ? createTheme(theme) : theme;
      }}
      save={(slot, themeId) =>
        api.saveIsland({ id: null, date: slot.date, start_min: slot.start_min ?? USUAL_HOUR, duration_min: slot.duration_min, theme_id: themeId!, title: name.trim(), note: null, done: false, calendar_entry_id: null }, false)
      }
    />
  );
}
