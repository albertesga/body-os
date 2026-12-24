// What can go on a day, as big tiles: one tap adds it. Anything else, or another length, in
// the folded form.
import { useState } from "react";
import { errorMessage } from "../../ipc/api";
import type { EntryKind } from "../../ipc/bindings/EntryKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { formatMinutes } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import { Layer } from "../../shared/Layer";
import { NumberField } from "../../shared/NumberField";
import { ENTRY_KIND_LABELS } from "../plan/labels";
import { activityLook, CARDIO, DAY_OFF, PADEL, routineLook, type Activity, type Look } from "./activities";

const OTHER_KINDS = (Object.keys(ENTRY_KIND_LABELS) as EntryKind[]).filter((k) => k !== "strength" && k !== "rest");

export function AddActivity(props: {
  title: string;
  routines: RoutineView[];
  byId: ReadonlyMap<string, Exercise>;
  onAdd: (activity: Activity) => Promise<void>;
  onClose: () => void;
}) {
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [kind, setKind] = useState<EntryKind>("sport");
  const [title, setTitle] = useState("Pádel");
  const [minutes, setMinutes] = useState<number | null>(60);
  const add = async (a: Activity) => {
    setBusy(true);
    try {
      await props.onAdd(a);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  const tile = (key: string, name: string, note: string, look: Look, activity: Activity) => (
    <li key={key}>
      <button type="button" className="tile" data-zone={look.zone} aria-label={name} disabled={busy} onClick={() => void add(activity)}>
        {look.art && <ExerciseArt exercise={look.art} decorative />}
        <span className="tile-name">{name}</span>
        <span className="tile-note">{note}</span>
      </button>
    </li>
  );
  const simple = (a: Activity) => tile(a.kind, a.title ?? "", a.duration_s ? `${a.duration_s / 60} min` : "Para descansar", activityLook(a, props.byId), a);

  return (
    <Layer label={props.title} onClose={props.onClose}>
      <div className="page add-activity">
        <h1>{props.title}</h1>
        {error && (
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        )}
        <ul className="tile-grid" aria-label="Qué añadir">
          {simple(PADEL)}
          {props.routines.map((r) =>
            tile(`r${r.routine.id}`, sessionName(r.routine.current.name), `Unos ${formatMinutes(r.estimated_duration_s)}`, routineLook(r.routine.current.items, props.byId), {
              kind: "strength",
              routine_id: r.routine.id,
              title: null,
              duration_s: null,
            }),
          )}
          {simple(CARDIO)}
          {simple(DAY_OFF)}
        </ul>
        {props.routines.length === 0 && <p className="muted">Cuando crees una rutina, también saldrá aquí.</p>}
        <details className="fold">
          <summary>Otra actividad u otra duración</summary>
          <form
            className="build-fields"
            aria-label="Otra actividad"
            noValidate
            onSubmit={(ev) => {
              ev.preventDefault();
              void add({ kind, routine_id: null, title, duration_s: minutes === null ? null : minutes * 60 });
            }}
          >
            <label>
              Nombre
              <input value={title} maxLength={80} onChange={(e) => setTitle(e.target.value)} />
            </label>
            <label>
              Tipo
              <select value={kind} onChange={(e) => setKind(e.target.value as EntryKind)}>
                {OTHER_KINDS.map((k) => (
                  <option key={k} value={k}>
                    {ENTRY_KIND_LABELS[k]}
                  </option>
                ))}
              </select>
            </label>
            <NumberField label="Minutos" optional value={minutes} min={1} max={600} onChange={setMinutes} />
            <button type="submit" className="btn btn-primary" disabled={busy}>
              Añadir
            </button>
          </form>
        </details>
      </div>
    </Layer>
  );
}
