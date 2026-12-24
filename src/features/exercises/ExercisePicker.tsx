// Illustrated gallery to choose exercises by tapping them: search, zones and tiles. It only
// says which one was tapped; who uses it decides what that means.
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { ZONE_LABELS, zoneOf, type Zone } from "../../shared/zones";
import { basicsFirst, NO_FILTERS } from "./filters";
import { ZoneTabs } from "./ZoneTabs";

export function ExercisePicker(props: {
  byId: ReadonlyMap<string, Exercise>;
  /** Exercises already chosen, in order: their tile shows the position. */
  chosen?: readonly string[];
  /** Shown before the rest while nothing is searched (e.g. those of the plan). */
  first?: { title: string; ids: readonly string[] };
  onPick: (exercise: Exercise) => void;
}) {
  const [query, setQuery] = useState("");
  const [mine, setMine] = useState(false);
  const [zone, setZone] = useState<Zone>();
  const [found, setFound] = useState<string[]>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let live = true;
    api.searchExercises({ ...NO_FILTERS, query: query.trim() || null, my_equipment_only: mine }).then(
      (ids) => {
        if (!live) return;
        setFound(ids);
        setError(undefined);
      },
      (e) => live && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [query, mine]);

  const list = found
    ?.flatMap((id) => props.byId.get(id) ?? [])
    .filter((e) => zone === undefined || zoneOf(e) === zone)
    .sort(basicsFirst);
  const plain = zone === undefined && !query.trim();
  const first = plain ? (list ?? []).filter((e) => props.first?.ids.includes(e.id)) : [];
  const rest = first.length > 0 ? list?.filter((e) => !first.includes(e)) : list;

  const tiles = (exercises: Exercise[], label: string) => (
    <ul className="tile-grid picker-grid" aria-label={label}>
      {exercises.map((e) => {
        const at = props.chosen?.indexOf(e.id) ?? -1;
        return (
          <li key={e.id}>
            <button type="button" className="tile" data-zone={zoneOf(e)} aria-pressed={props.chosen ? at >= 0 : undefined} aria-label={e.name.es} onClick={() => props.onPick(e)}>
              <ExerciseArt exercise={e} decorative />
              <span className="tile-name">{e.name.es}</span>
              <span className="tile-note">{ZONE_LABELS[zoneOf(e)]}</span>
              {at >= 0 && (
                <span className="badge picker-badge" aria-hidden="true">
                  {at + 1}
                </span>
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );

  return (
    <div className="picker">
      <div className="picker-search">
        <input type="search" aria-label="Buscar ejercicio" placeholder="Buscar un ejercicio" value={query} onChange={(e) => setQuery(e.target.value)} />
        <label className="check">
          <input type="checkbox" checked={mine} onChange={(e) => setMine(e.target.checked)} /> Solo con mi material
        </label>
      </div>
      <ZoneTabs zone={zone} onChange={setZone} />
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!list && !error && <p className="loading">Cargando…</p>}
      {first.length > 0 && (
        <>
          <h2>{props.first?.title}</h2>
          {tiles(first, props.first?.title ?? "")}
          <h2>Todos los demás</h2>
        </>
      )}
      {rest && rest.length > 0 && tiles(rest, "Ejercicios")}
      {list?.length === 0 && (
        <p className="empty" role="status">
          No hay ejercicios con esa búsqueda.
        </p>
      )}
    </div>
  );
}
