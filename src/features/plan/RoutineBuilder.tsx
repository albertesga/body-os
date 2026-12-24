// Full-screen builder of a routine: the illustrated gallery on one side and the routine on
// the other. Tapping an exercise adds it with the dose Rust gives to its kind; the rest is
// changed with − and +. It does not know where the routine is saved. Rust validates it all.
import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AppError } from "../../ipc/bindings/AppError";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import type { ValueRange } from "../../ipc/bindings/ValueRange";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { NumberField } from "../../shared/NumberField";
import { Stepper } from "../../shared/Stepper";
import { zoneOf } from "../../shared/zones";
import { ExercisePicker } from "../exercises/ExercisePicker";
import { formatRange } from "../exercises/labels";

export type RoutineDraft = { name: string; items: RoutineItem[]; target_duration_s: number | null; note: string | null };

/** Moves the whole range (8–12 → 9–13) without leaving its limits. */
export function shiftRange(r: ValueRange, by: number, max: number): ValueRange {
  const d = Math.max(1 - r.min, Math.min(max - r.max, by));
  return { min: r.min + d, max: r.max + d };
}

const REPS_MAX = 50;
const SECONDS_MAX = 600;
const TARGET_MIN = 10;
const TARGET_MAX = 180;

export function RoutineBuilder(props: {
  title: string;
  lead?: string;
  draft: { name: string; items: RoutineItem[]; target_duration_s: number | null };
  /** False when the routine is only changed for one day: it keeps its name and length. */
  named?: boolean;
  /** A new version of a routine can carry a note about what changed. */
  withNote?: boolean;
  /** Exercises of the plan that can take the place of each one, by exercise id. */
  alternatives?: ReadonlyMap<string, string[]>;
  exercises: Exercise[];
  saveLabel: string;
  onSave: (draft: RoutineDraft) => Promise<void>;
  /** A second way to save the same draft, e.g. in the routine and not only one day. */
  otherSave?: { label: string; onSave: (draft: RoutineDraft) => Promise<void> };
  onClose: () => void;
}) {
  const { draft, named = true } = props;
  const [name, setName] = useState(draft.name);
  const [target, setTarget] = useState(draft.target_duration_s);
  const [items, setItems] = useState<RoutineItem[]>(draft.items);
  const [note, setNote] = useState("");
  const [error, setError] = useState<{ field: string | null; message: string }>();
  const [saving, setSaving] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const byId = useMemo(() => new Map(props.exercises.map((e) => [e.id, e])), [props.exercises]);
  const nameOf = (id: string) => byId.get(id)?.name.es ?? "Ejercicio no disponible";
  const changed = items !== draft.items || name !== draft.name || target !== draft.target_duration_s || note.trim() !== "";
  const form = useRef<HTMLFormElement>(null);
  const stay = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (leaving) stay.current?.focus();
  }, [leaving]);
  // The value at fault can be inside "Ajustar": open it, so that it can be seen.
  const failed = error?.field?.match(/^items\.(\d+)/)?.[1];
  useEffect(() => {
    const details = failed === undefined ? undefined : form.current?.querySelectorAll<HTMLDetailsElement>(".build-more")[Number(failed)];
    if (details) details.open = true;
  }, [failed]);

  const edit = (f: (xs: RoutineItem[]) => RoutineItem[]) => {
    setItems(f);
    setLeaving(false);
    setError(undefined);
  };
  const patch = (i: number, p: Partial<RoutineItem>) => edit((xs) => xs.map((x, j) => (j === i ? { ...x, ...p } : x)));
  const remove = (id: string) => edit((xs) => xs.filter((x) => x.exercise_id !== id));
  const move = (i: number, d: -1 | 1) =>
    edit((xs) => {
      const next = [...xs];
      const [x] = next.splice(i, 1);
      if (x) next.splice(i + d, 0, x);
      return next;
    });
  // The dose of a new exercise comes from Rust: each kind has its own.
  const suggest = async (id: string, apply: (item: RoutineItem) => void) => {
    try {
      const [item] = await api.suggestRoutineItems([id]);
      if (item) apply(item);
    } catch (e) {
      setError({ field: null, message: errorMessage(e) });
    }
  };
  const toggle = (e: Exercise) => {
    if (items.some((x) => x.exercise_id === e.id)) return remove(e.id);
    void suggest(e.id, (item) => edit((xs) => (xs.some((x) => x.exercise_id === e.id) ? xs : [...xs, item])));
  };
  const swap = (i: number, id: string) => void suggest(id, (item) => edit((xs) => xs.map((x, j) => (j === i ? { ...item, slot: x.slot } : x))));

  // Closing again (Escape) goes back to the routine: only the button discards it.
  const close = () => (changed ? setLeaving(!leaving) : props.onClose());
  const save = async (how = props.onSave) => {
    setSaving(true);
    setError(undefined);
    try {
      await how({ name, items, target_duration_s: target, note: note.trim() || null });
    } catch (e) {
      const field = (e as AppError)?.field ?? null;
      const at = field?.match(/^items\.(\d+)/)?.[1];
      const which = at === undefined ? undefined : items[Number(at)];
      setError({ field, message: which ? `${nameOf(which.exercise_id)}: ${errorMessage(e)}` : errorMessage(e) });
      setSaving(false);
    }
  };
  const bad = (f: string) => error?.field === f || undefined;

  const range = (i: number, key: "reps" | "duration_s", max: number, unit: string) => {
    const r = items[i]?.[key];
    if (!r) return null;
    return (["min", "max"] as const).map((side) => (
      <NumberField
        key={side}
        label={`${unit} ${side === "min" ? "mín." : "máx."}`}
        value={r[side]}
        min={1}
        max={max}
        invalid={bad(`items.${i}.${key}`)}
        onChange={(n) => n !== null && patch(i, { [key]: { ...r, [side]: n } })}
      />
    ));
  };

  return (
    <Layer label={props.title} closeLabel="Cerrar sin guardar" className="builder" onClose={close}>
      <div className="builder-pick">
        <h1>{props.title}</h1>
        <p className="lead">{props.lead ?? "Toca un ejercicio para añadirlo. Tócalo otra vez para quitarlo."}</p>
        <ExercisePicker byId={byId} chosen={items.map((i) => i.exercise_id)} onPick={toggle} />
      </div>
      <form
        ref={form}
        className="builder-list"
        aria-label="Tu rutina"
        noValidate
        onSubmit={(ev) => {
          ev.preventDefault();
          void save();
        }}
      >
        <div className="builder-scroll">
          {named ? (
            <label className="field builder-name">
              <span>Nombre</span>
              <input value={name} maxLength={60} aria-invalid={bad("name")} onChange={(e) => setName(e.target.value)} />
            </label>
          ) : (
            <h2>{draft.name}</h2>
          )}
          {items.length === 0 ? (
            <p className="empty" role="status">
              Aún no hay ejercicios. Empieza tocando uno de la galería.
            </p>
          ) : (
            <ol className="build-items">
              {items.map((it, i) => {
                const e = byId.get(it.exercise_id);
                const label = nameOf(it.exercise_id);
                const side = e?.tracking.includes("side") ? " por lado" : "";
                const swaps = (props.alternatives?.get(it.exercise_id) ?? []).flatMap((id) => (items.some((x) => x.exercise_id === id) ? [] : (byId.get(id) ?? [])));
                return (
                  <li key={it.exercise_id} aria-label={label}>
                    <span className="thumb" data-zone={e && zoneOf(e)}>
                      <ExerciseArt exercise={e ?? { name: { es: "?", en: "?" } }} decorative />
                    </span>
                    <div className="build-body">
                      <div className="build-head">
                        <strong>{label}</strong>
                        <span className="build-actions">
                          <button type="button" className="icon-btn" aria-label={`Subir ${label}`} disabled={i === 0} onClick={() => move(i, -1)}>
                            ↑
                          </button>
                          <button type="button" className="icon-btn" aria-label={`Bajar ${label}`} disabled={i === items.length - 1} onClick={() => move(i, 1)}>
                            ↓
                          </button>
                          <button type="button" className="icon-btn" aria-label={`Quitar ${label}`} onClick={() => remove(it.exercise_id)}>
                            ×
                          </button>
                        </span>
                      </div>
                      <div className="build-steps">
                        <Stepper label="Series" of={label} text={String(it.sets)} min={it.sets <= 1} max={it.sets >= 10} onStep={(d) => patch(i, { sets: it.sets + d })} />
                        {it.reps && (
                          <Stepper label={`Repeticiones${side}`} of={label} text={formatRange(it.reps)} min={it.reps.min <= 1} max={it.reps.max >= REPS_MAX} onStep={(d) => patch(i, { reps: shiftRange(it.reps!, d, REPS_MAX) })} />
                        )}
                        {it.duration_s && (
                          <Stepper label={`Segundos${side}`} of={label} text={formatRange(it.duration_s)} min={it.duration_s.min <= 1} max={it.duration_s.max >= SECONDS_MAX} onStep={(d) => patch(i, { duration_s: shiftRange(it.duration_s!, d * 5, SECONDS_MAX) })} />
                        )}
                      </div>
                      <details className="build-more">
                        <summary aria-label={`Ajustar ${label}`}>Ajustar</summary>
                        <div className="build-fields">
                          {range(i, "reps", REPS_MAX, "Reps")}
                          {range(i, "duration_s", SECONDS_MAX, "Seg.")}
                          <NumberField label="RIR" optional value={it.rir_target} min={0} max={10} invalid={bad(`items.${i}.rir_target`)} onChange={(n) => patch(i, { rir_target: n })} />
                          <NumberField label="Descanso (s)" value={it.rest_s} min={0} max={600} step={15} invalid={bad(`items.${i}.rest_s`)} onChange={(n) => n !== null && patch(i, { rest_s: n })} />
                          <label className="wide">
                            Carga
                            <input value={it.load_intent ?? ""} maxLength={120} aria-invalid={bad(`items.${i}.load_intent`)} onChange={(ev) => patch(i, { load_intent: ev.target.value || null })} />
                          </label>
                        </div>
                        {swaps.length > 0 && (
                          <div className="build-swaps" role="group" aria-label={`Cambiar ${label} por otro parecido`}>
                            <span className="muted small">Cambiar por</span>
                            {swaps.map((s) => (
                              <button key={s.id} type="button" className="btn btn-ghost small" onClick={() => swap(i, s.id)}>
                                {s.name.es}
                              </button>
                            ))}
                          </div>
                        )}
                      </details>
                    </div>
                  </li>
                );
              })}
            </ol>
          )}
          {named && items.length > 0 && (
            <details className="fold">
              <summary>Duración{props.withNote && " y nota"}</summary>
              <div className="build-fields">
                <NumberField
                  label="Duración objetivo (min)"
                  optional={draft.target_duration_s === null}
                  placeholder={draft.target_duration_s === null ? "La de tu perfil" : undefined}
                  value={target === null ? null : Math.round(target / 60)}
                  min={TARGET_MIN}
                  max={TARGET_MAX}
                  invalid={bad("target_duration_s")}
                  onChange={(n) => setTarget(n === null ? null : n * 60)}
                />
                {props.withNote && (
                  <label className="wide">
                    Nota (opcional)
                    <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} />
                  </label>
                )}
              </div>
            </details>
          )}
        </div>
        <footer className="builder-foot">
          {error && (
            <p className="banner banner-error" role="alert">
              {error.message}
            </p>
          )}
          {leaving ? (
            <div className="builder-leave" role="alertdialog" aria-label="Cambios sin guardar">
              <p>Tienes cambios sin guardar.</p>
              <button type="button" className="btn btn-ghost" onClick={props.onClose}>
                Salir sin guardar
              </button>
              <button ref={stay} type="button" className="btn btn-primary" onClick={() => setLeaving(false)}>
                Seguir aquí
              </button>
            </div>
          ) : (
            <div className="builder-saves">
              <button type="submit" className="btn-go" disabled={saving || items.length === 0}>
                {items.length === 0 ? "Añade un ejercicio" : props.saveLabel}
              </button>
              {props.otherSave && (
                <button type="button" className="btn" disabled={saving || items.length === 0} onClick={() => void save(props.otherSave?.onSave)}>
                  {props.otherSave.label}
                </button>
              )}
            </div>
          )}
        </footer>
      </form>
    </Layer>
  );
}
