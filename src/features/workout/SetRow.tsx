import { useEffect, useRef, useState } from "react";
import type { SetInput } from "../../ipc/bindings/SetInput";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutSet } from "../../ipc/bindings/WorkoutSet";
import { formatNumber, incrementInUnit, parseNumber, toDisplay } from "../../shared/units";
import type { Autosave } from "./autosave";
import { PAIN_ADVICE } from "./labels";

type Fields = {
  load: string;
  reps: string;
  duration: string;
  rir: string;
  rpe: string;
  rest: string;
  pain: string;
  note: string;
  warmup: boolean;
};

const str = (n: number | null) => (n === null ? "" : formatNumber(n));

function fieldsOf(set: WorkoutSet, unit: WeightUnit): Fields {
  const v = set.values;
  return {
    load: v.load_kg === null ? "" : formatNumber(toDisplay(v.load_kg, unit)),
    reps: str(v.reps),
    duration: str(v.duration_s),
    rir: str(v.rir),
    rpe: str(v.rpe),
    rest: str(v.rest_s),
    pain: str(v.pain),
    note: v.note ?? "",
    warmup: v.is_warmup,
  };
}

const sameFields = (a: Fields, b: Fields) => (Object.keys(a) as (keyof Fields)[]).every((k) => a[k] === b[k]);

/** Builds the IPC input, or the name of the first field that is not a number. */
function toInput(f: Fields, unit: WeightUnit): SetInput | string {
  const num = (text: string, field: string) => {
    const n = parseNumber(text);
    if (n === undefined) throw field;
    return n;
  };
  try {
    const int = (text: string, field: string) => {
      const n = num(text, field);
      if (n !== null && !Number.isInteger(n)) throw field;
      return n;
    };
    return {
      load: num(f.load, "load"),
      unit,
      reps: int(f.reps, "reps"),
      duration_s: int(f.duration, "duration_s"),
      rir: int(f.rir, "rir"),
      rpe: num(f.rpe, "rpe"),
      rest_s: int(f.rest, "rest_s"),
      pain: int(f.pain, "pain"),
      note: f.note.trim() ? f.note : null,
      is_warmup: f.warmup,
    };
  } catch (field) {
    return String(field);
  }
}

export function SetRow(props: {
  set: WorkoutSet;
  number: number;
  unit: WeightUnit;
  timed: boolean;
  external: boolean;
  incrementKg: number;
  readOnly?: boolean;
  /** Keeps the pending save even if this row goes away. */
  autosave?: Autosave;
  onSave: (input: SetInput) => Promise<string | undefined>;
  onComplete: (input: SetInput) => Promise<string | undefined>;
  onDelete: () => void;
}) {
  const { set, unit } = props;
  const stored = fieldsOf(set, unit);
  const [f, setF] = useState<Fields>(stored);
  const [seen, setSeen] = useState<Fields>(stored);
  if (!sameFields(stored, seen)) {
    setSeen(stored);
    // Nothing typed here: take what Rust proposes after completing the set before.
    if (sameFields(f, seen)) setF(stored);
  }
  const [error, setError] = useState<string>();
  const [more, setMore] = useState(false);
  // Mirrors `f` for handlers that run before the next render.
  const latest = useRef(f);
  useEffect(() => {
    latest.current = f;
  }, [f]);
  const saveKey = `set-${set.id}`;
  const done = set.completed_at !== null;
  const label = `Serie ${props.number}`;

  const save = async (next: Fields) => {
    const input = toInput(next, unit);
    if (typeof input === "string") {
      setError("Introduce un número válido.");
      return;
    }
    setError(await props.onSave(input));
  };

  const change = (patch: Partial<Fields>) => {
    const next = { ...latest.current, ...patch };
    latest.current = next;
    setF(next);
    props.autosave?.schedule(saveKey, () => save(next));
  };

  const complete = async () => {
    const input = toInput(latest.current, unit);
    if (typeof input === "string") {
      setError("Introduce un número válido.");
      return;
    }
    await props.autosave?.settle(saveKey);
    setError(await props.onComplete(input));
  };

  const bump = (field: "load" | "reps" | "duration", delta: number) => {
    const current = parseNumber(latest.current[field]) ?? 0;
    const next = Math.max(0, Math.round((current + delta) * 100) / 100);
    change({ [field]: formatNumber(next) } as Partial<Fields>);
  };

  const inc = incrementInUnit(props.incrementKg, unit);
  const pain = parseNumber(f.pain);
  const ro = props.readOnly;

  return (
    <li className={`set-row${done ? " set-done" : ""}${f.warmup ? " set-warmup" : ""}`} aria-label={`${label}${done ? ", completada" : ""}`}>
      <div className="set-main">
        <span className="set-number" aria-hidden="true">
          {done ? "✓" : props.number}
        </span>
        <div className="set-field">
          <label htmlFor={`load-${set.id}`}>{props.external ? `Peso (${unit})` : `Lastre (${unit})`}</label>
          <div className="num-stepper">
            {!ro && (
              <button type="button" className="icon-btn" aria-label={`Restar ${formatNumber(inc)} ${unit} en ${label}`} onClick={() => bump("load", -inc)}>
                −
              </button>
            )}
            <input id={`load-${set.id}`} inputMode="decimal" value={f.load} readOnly={ro} onChange={(e) => change({ load: e.target.value })} />
            {!ro && (
              <button type="button" className="icon-btn" aria-label={`Sumar ${formatNumber(inc)} ${unit} en ${label}`} onClick={() => bump("load", inc)}>
                +
              </button>
            )}
          </div>
        </div>
        {props.timed ? (
          <div className="set-field">
            <label htmlFor={`dur-${set.id}`}>Segundos</label>
            <div className="num-stepper">
              {!ro && (
                <button type="button" className="icon-btn" aria-label={`Restar 5 s en ${label}`} onClick={() => bump("duration", -5)}>
                  −
                </button>
              )}
              <input id={`dur-${set.id}`} inputMode="numeric" value={f.duration} readOnly={ro} onChange={(e) => change({ duration: e.target.value })} />
              {!ro && (
                <button type="button" className="icon-btn" aria-label={`Sumar 5 s en ${label}`} onClick={() => bump("duration", 5)}>
                  +
                </button>
              )}
            </div>
          </div>
        ) : (
          <div className="set-field">
            <label htmlFor={`reps-${set.id}`}>Reps</label>
            <div className="num-stepper">
              {!ro && (
                <button type="button" className="icon-btn" aria-label={`Restar 1 repetición en ${label}`} onClick={() => bump("reps", -1)}>
                  −
                </button>
              )}
              <input id={`reps-${set.id}`} inputMode="numeric" value={f.reps} readOnly={ro} onChange={(e) => change({ reps: e.target.value })} />
              {!ro && (
                <button type="button" className="icon-btn" aria-label={`Sumar 1 repetición en ${label}`} onClick={() => bump("reps", 1)}>
                  +
                </button>
              )}
            </div>
          </div>
        )}
        <div className="set-field set-field-narrow">
          <label htmlFor={`rir-${set.id}`}>RIR</label>
          <input id={`rir-${set.id}`} inputMode="numeric" value={f.rir} readOnly={ro} onChange={(e) => change({ rir: e.target.value })} />
        </div>
        {!ro && (
          <div className="set-actions">
            {!done && (
              <button type="button" className="btn btn-primary btn-complete" onClick={() => void complete()} aria-label={`Completar ${label.toLowerCase()}`}>
                Completar serie
              </button>
            )}
            {!done && (
              <button type="button" className="btn btn-ghost small" onClick={props.onDelete} aria-label={`Eliminar ${label.toLowerCase()}`}>
                Eliminar
              </button>
            )}
            <button type="button" className="btn btn-ghost small" aria-expanded={more} onClick={() => setMore(!more)} aria-label={`Más datos de ${label.toLowerCase()}`}>
              Más
            </button>
          </div>
        )}
      </div>
      {(more || (ro && (f.rpe || f.note || f.pain || f.rest))) && (
        <div className="set-more">
          <label className="set-field set-field-narrow">
            <span>RPE (opcional)</span>
            <input inputMode="decimal" value={f.rpe} readOnly={ro} onChange={(e) => change({ rpe: e.target.value })} />
          </label>
          {!props.timed && (
            <label className="set-field set-field-narrow">
              <span>Duración (s)</span>
              <input inputMode="numeric" value={f.duration} readOnly={ro} onChange={(e) => change({ duration: e.target.value })} />
            </label>
          )}
          <label className="set-field set-field-narrow">
            <span>Descanso (s)</span>
            <input inputMode="numeric" value={f.rest} readOnly={ro} onChange={(e) => change({ rest: e.target.value })} />
          </label>
          <label className="set-field set-field-narrow">
            <span>Dolor o molestias (0–10)</span>
            <input inputMode="numeric" value={f.pain} readOnly={ro} onChange={(e) => change({ pain: e.target.value })} />
          </label>
          <label className="set-field set-check">
            <input type="checkbox" checked={f.warmup} disabled={ro} onChange={(e) => change({ warmup: e.target.checked })} />
            <span>Calentamiento</span>
          </label>
          <label className="set-field grow">
            <span>Notas</span>
            <input value={f.note} readOnly={ro} maxLength={500} onChange={(e) => change({ note: e.target.value })} />
          </label>
        </div>
      )}
      {typeof pain === "number" && pain > 0 && (
        <p className="banner banner-warn small" role="note">
          {PAIN_ADVICE}
        </p>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </li>
  );
}
