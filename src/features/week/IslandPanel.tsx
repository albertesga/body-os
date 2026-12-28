// Everything about one island. New islands and changes are saved with the button; the
// grid shows the hour being edited meanwhile.
import { useEffect, useRef, useState } from "react";
import type { AppError } from "../../ipc/bindings/AppError";
import type { IslandInput } from "../../ipc/bindings/IslandInput";
import type { IslandSession } from "../../ipc/bindings/IslandSession";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import { hourText, parseHour } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { useFirstError } from "../../shared/useFirstError";
import { isWorkshop, longestFor } from "../learn/labels";
import { Field, FieldError, invalidProps } from "./Field";
import { MAX_DURATION, MIN_DURATION, MIN_STUDY } from "./layout";
import { colorVars } from "./palette";
import { readyThemes } from "./readyThemes";
import { StudyChoice, studyLengthError } from "./StudyPanel";

export type Slot = { date: string; start_min: number; duration_min: number };

export const sameSlot = (a: Slot, b: Slot) => a.date === b.date && a.start_min === b.start_min && a.duration_min === b.duration_min;

export function IslandPanel(props: {
  island: IslandInput;
  /** Grows each time the island is moved on the grid. */
  moves?: number;
  /** Name of the session it stands for. */
  sessionTitle?: string;
  session?: IslandSession | null;
  themes: PlanTheme[];
  onSlot: (s: Slot) => void;
  /** Resolves to the error to show, if any. */
  onSave: (i: IslandInput) => Promise<AppError | undefined>;
  /** Creates the theme of that name, offered but not created yet: its id, or the error to show. */
  onNewTheme: (name: string) => Promise<number | AppError>;
  /** A new island of Aprender can be a study session: its longest length and how to save it. */
  study?: { max: number; onSave: (domainId: string, s: Slot) => Promise<AppError | undefined> };
  onRemove?: () => void;
  onClose: () => void;
  onStart?: () => void;
  /** Only for padel: its opponents and result. */
  onMatch?: () => void;
  onStatus?: (to: "complete" | "reopen") => void;
}) {
  const { island, session } = props;
  const isNew = island.id === null;
  const linked = island.calendar_entry_id !== null;
  const [form, setForm] = useState(island);
  const [minutes, setMinutes] = useState(String(island.duration_min));
  const [hour, setHour] = useState(hourText(island.start_min));
  const [error, setError] = useState<AppError>();
  const [busy, setBusy] = useState(false);
  const [subject, setSubject] = useState<{ id: string; name: string } | null>(null);
  /** Name of the theme picked, when it does not exist yet. */
  const [fresh, setFresh] = useState<string>();
  const name = useRef<HTMLInputElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const panel = useRef<HTMLFormElement>(null);
  useFirstError(panel, error);

  // The island was dragged while open: take its new hour, keep the rest of what is typed.
  const [seen, setSeen] = useState({ slot: island as Slot, moves: props.moves });
  if (seen.moves !== props.moves || !sameSlot(seen.slot, island)) {
    setSeen({ slot: island, moves: props.moves });
    setForm({ ...form, date: island.date, start_min: island.start_min, duration_min: island.duration_min });
    setMinutes(String(island.duration_min));
    setHour(hourText(island.start_min));
  }

  useEffect(() => {
    if (!isNew) return;
    (name.current ?? title.current)?.focus({ preventScroll: true });
    name.current?.select();
  }, [isNew]);

  const patch = (p: Partial<IslandInput>) => {
    const next = { ...form, ...p };
    setForm(next);
    if (!sameSlot(next, form)) props.onSlot(next);
  };
  const KNOWN = ["title", "theme_id", "date", "start_min", "duration_min", "note"];
  const fixed = session ? !session.movable : false;
  const canStudy = isNew && fresh === undefined && !linked && props.study !== undefined && props.themes.find((t) => t.id === form.theme_id)?.key === "learn";
  const studying = canStudy ? subject : null;
  const [shortest, longest] = studying && props.study ? [MIN_STUDY, longestFor(studying.id, props.study.max)] : [MIN_DURATION, MAX_DURATION];
  const options = props.themes.filter((t) => !t.archived || t.id === island.theme_id);

  return (
    <form
      ref={panel}
      className="wk-panel"
      aria-label={isNew ? "Nueva isla" : "Isla"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        const start = parseHour(hour);
        const length = Number(minutes);
        const fail = (field: string, message: string) => setError({ kind: "validation", field, message });
        if (start === null) return fail("start_min", "Escribe la hora de inicio.");
        if (!form.date) return fail("date", "Elige un día.");
        if (!Number.isInteger(length) || length < shortest || length > longest)
          return fail("duration_min", studying ? studyLengthError(longest) : "La duración debe estar entre 15 minutos y 12 horas.");
        // What Rust would reject, before creating a theme that would be left with no island.
        if (fresh !== undefined && !linked && !form.title?.trim()) return fail("title", "Escribe un nombre.");
        if (fresh !== undefined && start + length > 24 * 60) return fail("duration_min", "La isla tiene que terminar antes de medianoche.");
        setBusy(true);
        setError(undefined);
        const slot = { date: form.date, start_min: start, duration_min: length };
        const saveIsland = async () => {
          let theme_id = form.theme_id;
          if (fresh !== undefined) {
            const made = await props.onNewTheme(fresh);
            if (typeof made !== "number") return made;
            theme_id = made;
            // It exists from now on, even if the island fails.
            setFresh(undefined);
            setForm((f) => ({ ...f, theme_id }));
          }
          return props.onSave({ ...form, ...slot, theme_id, note: form.note?.trim() || null });
        };
        void (studying && props.study ? props.study.onSave(studying.id, slot) : saveIsland()).then((err) => {
          setBusy(false);
          setError(err);
        });
      }}
    >
      <header>
        <h2 ref={title} tabIndex={-1}>
          {linked ? props.sessionTitle : isNew ? "Nueva isla" : "Isla"}
        </h2>
        <button type="button" className="btn btn-ghost" onClick={props.onClose}>
          Cerrar
        </button>
      </header>
      {session && props.onStart && (
        <button type="button" className="btn btn-primary wk-start" onClick={props.onStart}>
          Empezar
        </button>
      )}
      {props.onMatch && (
        <button type="button" className="btn wk-start" onClick={props.onMatch}>
          Datos del partido
        </button>
      )}
      {!linked && (
        <Field label="Nombre" field="title" error={error}>
          <input ref={name} value={studying?.name ?? form.title ?? ""} maxLength={80} disabled={studying !== null} onChange={(e) => patch({ title: e.target.value })} {...invalidProps(error, "title")} />
        </Field>
      )}
      <fieldset className="wk-themes">
        <legend>Tema</legend>
        {options.map((t) => (
          <label key={t.id} style={colorVars(t.color)}>
            <input type="radio" name="theme" checked={fresh === undefined && form.theme_id === t.id} onChange={() => (setFresh(undefined), patch({ theme_id: t.id }))} />
            {t.name}
          </label>
        ))}
        {readyThemes(props.themes).map((t) => (
          <label key={t.name} style={colorVars(t.color)}>
            <input type="radio" name="theme" checked={fresh === t.name} onChange={() => setFresh(t.name)} />
            {t.name}
          </label>
        ))}
        <FieldError field="theme_id" error={error} />
      </fieldset>
      {canStudy && (
        <StudyChoice
          value={subject?.id ?? null}
          onChange={(domain, sessionMinutes) => {
            const length = domain ? Math.min(sessionMinutes, longestFor(domain.id, props.study?.max ?? sessionMinutes)) : island.duration_min;
            // Lengths differ a lot between an island, a session and a workshop: the usual one of each.
            if (!domain !== !subject || isWorkshop(domain?.id) !== isWorkshop(subject?.id)) {
              setMinutes(String(length));
              patch({ duration_min: length });
            }
            setSubject(domain);
            setError(undefined);
          }}
        />
      )}
      {fixed && <p className="wk-hint">Esta sesión ya está hecha o tiene registro: se queda en su hora.</p>}
      <Field label="Día" field="date" error={error}>
        <input type="date" value={form.date} disabled={fixed} onChange={(e) => patch({ date: e.target.value })} {...invalidProps(error, "date")} />
      </Field>
      <div className="wk-two">
        <Field label="Empieza" field="start_min" error={error}>
          <input
            type="time"
            value={hour}
            disabled={fixed}
            onChange={(e) => {
              setHour(e.target.value);
              const m = parseHour(e.target.value);
              if (m !== null) patch({ start_min: m });
            }}
            {...invalidProps(error, "start_min")}
          />
        </Field>
        <Field label="Minutos" field="duration_min" error={error}>
          <input
            type="number"
            min={shortest}
            max={longest}
            step={5}
            value={minutes}
            disabled={fixed}
            onChange={(e) => {
              setMinutes(e.target.value);
              const n = Number(e.target.value);
              if (Number.isInteger(n) && n >= shortest && n <= longest) patch({ duration_min: n });
            }}
            {...invalidProps(error, "duration_min")}
          />
        </Field>
      </div>
      {!studying && (
        <Field label="Nota" field="note" error={error}>
          <textarea rows={2} maxLength={500} value={form.note ?? ""} onChange={(e) => patch({ note: e.target.value })} {...invalidProps(error, "note")} />
        </Field>
      )}
      {!linked && !isNew && (
        <label className="wk-check">
          <input type="checkbox" checked={form.done} onChange={(e) => patch({ done: e.target.checked })} />
          Hecha
        </label>
      )}
      {session && props.onStatus && (
        <button type="button" className="btn-text" onClick={(e) => isFirstClick(e) && props.onStatus?.(session.status === "pending" ? "complete" : "reopen")}>
          {session.status === "pending" ? "Marcar como hecha" : "Volver a dejarla pendiente"}
        </button>
      )}
      <div className="wk-actions">
        {error && !KNOWN.includes(error.field ?? "") && (
          <p className="banner banner-error" role="alert">
            {error.message}
          </p>
        )}
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar
        </button>
        {props.onRemove && (
          <button type="button" className="btn btn-ghost" onClick={props.onRemove}>
            {linked ? "Quitar hora" : "Quitar"}
          </button>
        )}
      </div>
    </form>
  );
}
