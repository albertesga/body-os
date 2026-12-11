// Exercise library: search and filters, the user's selection per muscle, exercise
// sheets and custom exercises. The user is never forced to use a given exercise.
import { useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { EquipmentKind } from "../../ipc/bindings/EquipmentKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseFilters } from "../../ipc/bindings/ExerciseFilters";
import type { ExerciseLevel } from "../../ipc/bindings/ExerciseLevel";
import type { MovementPattern } from "../../ipc/bindings/MovementPattern";
import type { Participation } from "../../ipc/bindings/Participation";
import { CustomExerciseForm } from "./CustomExerciseForm";
import { ExerciseSheet } from "./ExerciseSheet";
import { EQUIPMENT_KIND_LABELS, LEVEL_LABELS, MUSCLE_LABELS, PARTICIPATION_LABELS, PATTERN_LABELS, ROLE_LABELS } from "./labels";
import { MuscleSelectionEditor } from "./MuscleSelectionEditor";
import { addEntry, removeEntry } from "./selectionEdit";
import type { ExerciseLibraryApi } from "./useExerciseLibrary";

const EMPTY: ExerciseFilters = {
  query: null,
  muscle_id: null,
  participation: null,
  pattern: null,
  equipment: null,
  level: null,
  favorites_only: false,
  custom_only: false,
  my_equipment_only: false,
};

type Panel = { kind: "none" } | { kind: "sheet"; id: string } | { kind: "form"; base?: Exercise; editing: boolean };

export function ExerciseLibraryScreen(props: {
  lib: ExerciseLibraryApi;
  catalog: AnatomyCatalog;
  initialMuscle?: string | null;
  onShowOnMap: (exerciseId: string) => void;
  onOpenCredits?: () => void;
}) {
  const { lib } = props;
  const [filters, setFilters] = useState<ExerciseFilters>({ ...EMPTY, muscle_id: props.initialMuscle ?? null });
  const [ids, setIds] = useState<string[]>();
  const [searchError, setSearchError] = useState<string>();
  const [panel, setPanel] = useState<Panel>({ kind: "none" });
  const [notice, setNotice] = useState<string>();
  const library = lib.library;

  useEffect(() => {
    if (!library) return;
    let alive = true;
    api.searchExercises(filters).then(
      (r) => {
        if (!alive) return;
        setIds(r);
        setSearchError(undefined);
      },
      (e) => alive && setSearchError(errorMessage(e)),
    );
    return () => {
      alive = false;
    };
    // `library` changes after favorites, custom exercises or equipment edits.
  }, [filters, library]);

  const set = (patch: Partial<ExerciseFilters>) => setFilters((f) => ({ ...f, ...patch }));
  const dirty = JSON.stringify(filters) !== JSON.stringify(EMPTY);
  const favorites = useMemo(() => new Set(library?.favorites ?? []), [library]);

  if (lib.error) return <p className="banner banner-error" role="alert">{lib.error}</p>;
  if (!library) return <p className="loading">Cargando biblioteca…</p>;

  const muscle = filters.muscle_id;
  const active = library.selection.filter((s) => s.muscle_id === muscle);
  const roleOf = (id: string) => active.find((s) => s.exercise_id === id)?.role;
  const coverage = library.coverage.find((c) => c.muscle_id === muscle)?.coverage ?? "none";
  const entries = active.map((s) => ({ exercise_id: s.exercise_id, role: s.role, alternative_for: s.alternative_for }));
  const open = panel.kind === "sheet" ? lib.byId.get(panel.id) : undefined;

  async function toggleSelected(id: string) {
    if (!muscle) return;
    const next = roleOf(id) ? removeEntry(entries, id) : addEntry(entries, id);
    setNotice(await lib.setMuscleExercises(muscle, next));
  }

  return (
    <div className="library" data-panel={panel.kind !== "none" || undefined}>
      <section className="library-main" aria-label="Biblioteca de ejercicios">
        <header className="library-head">
          <div>
            <h1>Ejercicios</h1>
            <p className="muted small">Elige los ejercicios que quieras para cada músculo. Ninguno es obligatorio.</p>
          </div>
          <button type="button" className="btn btn-primary" onClick={() => setPanel({ kind: "form", editing: false })}>
            Crear ejercicio propio
          </button>
        </header>

        <form className="filters" role="search" aria-label="Filtros" onSubmit={(e) => e.preventDefault()}>
          <div className="field grow">
            <label htmlFor="f-query">Buscar</label>
            <input id="f-query" type="search" placeholder="Nombre en español o inglés" value={filters.query ?? ""} onChange={(e) => set({ query: e.target.value || null })} />
          </div>
          <div className="field">
            <label htmlFor="f-muscle">Músculo</label>
            <select id="f-muscle" value={filters.muscle_id ?? ""} onChange={(e) => set({ muscle_id: e.target.value || null })}>
              <option value="">Todos</option>
              {Object.entries(MUSCLE_LABELS).map(([id, l]) => (
                <option key={id} value={id}>
                  {l}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="f-part">Participación</label>
            <select id="f-part" value={filters.participation ?? ""} onChange={(e) => set({ participation: (e.target.value || null) as Participation | null })}>
              <option value="">Cualquiera</option>
              {(Object.keys(PARTICIPATION_LABELS) as Participation[]).map((p) => (
                <option key={p} value={p}>
                  {PARTICIPATION_LABELS[p]}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="f-pattern">Patrón</label>
            <select id="f-pattern" value={filters.pattern ?? ""} onChange={(e) => set({ pattern: (e.target.value || null) as MovementPattern | null })}>
              <option value="">Todos</option>
              {(Object.keys(PATTERN_LABELS) as MovementPattern[]).map((p) => (
                <option key={p} value={p}>
                  {PATTERN_LABELS[p]}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="f-equipment">Equipamiento</label>
            <select id="f-equipment" value={filters.equipment ?? ""} onChange={(e) => set({ equipment: (e.target.value || null) as EquipmentKind | null })}>
              <option value="">Todo</option>
              {(Object.keys(EQUIPMENT_KIND_LABELS) as EquipmentKind[]).map((k) => (
                <option key={k} value={k}>
                  {EQUIPMENT_KIND_LABELS[k]}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor="f-level">Dificultad</label>
            <select id="f-level" value={filters.level ?? ""} onChange={(e) => set({ level: (e.target.value || null) as ExerciseLevel | null })}>
              <option value="">Todas</option>
              {(Object.keys(LEVEL_LABELS) as ExerciseLevel[]).map((l) => (
                <option key={l} value={l}>
                  {LEVEL_LABELS[l]}
                </option>
              ))}
            </select>
          </div>
          <div className="filter-checks">
            <label className="check">
              <input type="checkbox" checked={filters.favorites_only} onChange={(e) => set({ favorites_only: e.target.checked })} /> Favoritos
            </label>
            <label className="check">
              <input type="checkbox" checked={filters.custom_only} onChange={(e) => set({ custom_only: e.target.checked })} /> Propios
            </label>
            <label className="check">
              <input type="checkbox" checked={filters.my_equipment_only} onChange={(e) => set({ my_equipment_only: e.target.checked })} /> Solo mi equipamiento
            </label>
            <button type="button" className="btn btn-ghost" disabled={!dirty} onClick={() => setFilters(EMPTY)}>
              Limpiar filtros
            </button>
          </div>
        </form>

        {muscle && (
          <MuscleSelectionEditor
            muscleId={muscle}
            active={library.selection}
            byId={lib.byId}
            coverage={coverage}
            onChange={(next) => lib.setMuscleExercises(muscle, next)}
            onOpen={(id) => setPanel({ kind: "sheet", id })}
          />
        )}
        {notice && (
          <p className="banner banner-error" role="alert">
            {notice}
          </p>
        )}
        {searchError && (
          <p className="banner banner-error" role="alert">
            {searchError}
          </p>
        )}

        <p className="muted small" aria-live="polite">
          {ids ? `${ids.length} ${ids.length === 1 ? "ejercicio" : "ejercicios"}` : "Buscando…"}
        </p>
        {ids && ids.length === 0 ? (
          <div className="empty" role="status">
            <p>Ningún ejercicio cumple los filtros.</p>
            <button type="button" className="btn" onClick={() => setFilters(EMPTY)}>
              Limpiar filtros
            </button>{" "}
            <button type="button" className="btn" onClick={() => setPanel({ kind: "form", editing: false })}>
              Crear ejercicio propio
            </button>
          </div>
        ) : (
          <ul className="ex-list">
            {(ids ?? []).map((id) => {
              const e = lib.byId.get(id);
              if (!e) return null;
              const role = roleOf(id);
              return (
                <li key={id} data-open={panel.kind === "sheet" && panel.id === id ? "" : undefined}>
                  <button type="button" className="ex-main" onClick={() => setPanel({ kind: "sheet", id })}>
                    <span className="ex-name">
                      {e.name.es}
                      {e.origin === "custom" && <span className="tag">propio</span>}
                      {favorites.has(id) && (
                        <span className="tag tag-fav" aria-label="Favorito">
                          ★
                        </span>
                      )}
                      {role && <span className="tag tag-role">{ROLE_LABELS[role]}</span>}
                    </span>
                    <span className="muted small">
                      {PATTERN_LABELS[e.pattern]} · {LEVEL_LABELS[e.level]} · {e.equipment.map((s) => s.map((k) => EQUIPMENT_KIND_LABELS[k]).join(" + ")).join(" / ")}
                    </span>
                  </button>
                  {muscle && (
                    <button type="button" className="btn" aria-pressed={!!role} aria-label={`${role ? "Quitar" : "Añadir"} ${e.name.es}`} onClick={() => void toggleSelected(id)}>
                      {role ? "Quitar" : "Añadir"}
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>

      {panel.kind === "sheet" && open && (
        <aside className="library-side" aria-label="Ficha del ejercicio">
          <ExerciseSheet
            exercise={open}
            library={library}
            catalog={props.catalog}
            byId={lib.byId}
            favorite={favorites.has(open.id)}
            onFavorite={(f) => void lib.setFavorite(open.id, f).then(setNotice)}
            onOpen={(id) => setPanel({ kind: "sheet", id })}
            onShowOnMap={props.onShowOnMap}
            onEdit={open.origin === "custom" ? () => setPanel({ kind: "form", base: open, editing: true }) : undefined}
            onArchive={open.origin === "custom" ? (a) => void lib.archiveCustom(open.id, a).then(setNotice) : undefined}
            onOpenCredits={props.onOpenCredits}
            onClose={() => setPanel({ kind: "none" })}
          />
          {open.origin === "catalog" && (
            <button type="button" className="btn side-extra" onClick={() => setPanel({ kind: "form", base: open, editing: false })}>
              Crear una copia propia
            </button>
          )}
        </aside>
      )}
      {panel.kind === "form" && (
        <aside className="library-side" aria-label="Ejercicio propio">
          <CustomExerciseForm
            key={panel.base?.id ?? "new"}
            initial={panel.base}
            editing={panel.editing}
            onCancel={() => setPanel(panel.base ? { kind: "sheet", id: panel.base.id } : { kind: "none" })}
            onSave={async (input) => {
              const r = await lib.saveCustom(panel.editing ? (panel.base?.id ?? null) : null, input);
              if (r.exercise) setPanel({ kind: "sheet", id: r.exercise.id });
              return r;
            }}
          />
        </aside>
      )}
    </div>
  );
}
