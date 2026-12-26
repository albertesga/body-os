// Exercise gallery: pictures first, filtered by zone, by a tap on the body or by name.
// The rest of filters, the user's selection per muscle and custom exercises are one step
// away. The user is never forced to use a given exercise.
import { useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { EquipmentKind } from "../../ipc/bindings/EquipmentKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseFilters } from "../../ipc/bindings/ExerciseFilters";
import type { ExerciseLevel } from "../../ipc/bindings/ExerciseLevel";
import type { FlexibilityZone } from "../../ipc/bindings/FlexibilityZone";
import type { MovementPattern } from "../../ipc/bindings/MovementPattern";
import type { Participation } from "../../ipc/bindings/Participation";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { ZONE_LABELS, zoneOf, zoneOfMuscle, type Zone } from "../../shared/zones";
import { CustomExerciseForm } from "./CustomExerciseForm";
import { ExerciseSheet } from "./ExerciseSheet";
import { EQUIPMENT_KIND_LABELS, FLEXIBILITY_ROLE_LABELS, FLEXIBILITY_ZONE_LABELS, LEVEL_LABELS, muscleLabel, MUSCLE_LABELS, PARTICIPATION_LABELS, PATTERN_LABELS, ROLE_LABELS } from "./labels";
import { MuscleFilterMap } from "./MuscleFilterMap";
import { MuscleSelectionEditor } from "./MuscleSelectionEditor";
import { addEntry, removeEntry } from "./selectionEdit";
import { basicsFirst, NO_FILTERS } from "./filters";
import { ZoneTabs } from "./ZoneTabs";
import type { ExerciseLibraryApi } from "./useExerciseLibrary";

type Panel = { kind: "none" } | { kind: "sheet"; id: string } | { kind: "form"; base?: Exercise; editing: boolean };

export function ExerciseLibraryScreen(props: {
  lib: ExerciseLibraryApi;
  catalog: AnatomyCatalog;
  initialMuscle?: string | null;
  onShowOnMap: (exerciseId: string) => void;
  onOpenCredits?: () => void;
}) {
  const { lib } = props;
  const [filters, setFilters] = useState<ExerciseFilters>({ ...NO_FILTERS, muscle_id: props.initialMuscle ?? null });
  const [zone, setZone] = useState<Zone>();
  const [found, setFound] = useState<string[]>();
  const [searchError, setSearchError] = useState<string>();
  const [panel, setPanel] = useState<Panel>({ kind: "none" });
  const [notice, setNotice] = useState<string>();
  const [planIds, setPlanIds] = useState<string[]>([]);
  const library = lib.library;

  useEffect(() => {
    // Without a plan, or if it cannot be read, the gallery is a single list.
    api.getPlan().then(
      (p) => setPlanIds([...new Set(p.routines.filter((r) => !r.routine.archived).flatMap((r) => r.routine.current.items.map((i) => i.exercise_id)))]),
      () => setPlanIds([]),
    );
  }, []);

  useEffect(() => {
    if (!library) return;
    let alive = true;
    api.searchExercises(filters).then(
      (r) => {
        if (!alive) return;
        setFound(r);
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
  const dirty = zone !== undefined || JSON.stringify(filters) !== JSON.stringify(NO_FILTERS);
  const clear = () => {
    setFilters(NO_FILTERS);
    setZone(undefined);
  };
  const favorites = useMemo(() => new Set(library?.favorites ?? []), [library]);

  if (lib.error) return <p className="banner banner-error" role="alert">{lib.error}</p>;
  if (!library) return <p className="loading">Cargando biblioteca…</p>;

  const ids = found
    ?.flatMap((id) => lib.byId.get(id) ?? [])
    .filter((e) => zone === undefined || zoneOf(e) === zone)
    .sort(basicsFirst)
    .map((e) => e.id);
  const extra = [filters.participation, filters.pattern, filters.equipment, filters.level, filters.custom_only].filter(Boolean).length;
  const muscle = filters.muscle_id;
  const active = library.selection.filter((s) => s.muscle_id === muscle);
  const roleOf = (id: string) => active.find((s) => s.exercise_id === id)?.role;
  const coverage = library.coverage.find((c) => c.muscle_id === muscle)?.coverage ?? "none";
  const entries = active.map((s) => ({ exercise_id: s.exercise_id, role: s.role, alternative_for: s.alternative_for }));
  const open = panel.kind === "sheet" ? lib.byId.get(panel.id) : undefined;

  // Without filters the user's own exercises come first; a search is a single list.
  const inPlan = dirty ? [] : planIds.filter((id) => ids?.includes(id));

  const tile = (id: string) => {
    const e = lib.byId.get(id);
    if (!e) return null;
    const role = roleOf(id);
    return (
      <li key={id} data-zone={zoneOf(e)}>
        <button type="button" className="tile ex-main" onClick={() => setPanel({ kind: "sheet", id })}>
          <ExerciseArt exercise={e} decorative />
          <span className="ex-name tile-name">
            {e.name.es}
            {e.origin === "custom" && <span className="tag">propio</span>}
            {role && <span className="tag tag-role">{ROLE_LABELS[role]}</span>}
          </span>
          <span className="tile-note">{filters.flexibility_only && e.flexibility ? FLEXIBILITY_ROLE_LABELS[e.flexibility.role] : ZONE_LABELS[zoneOf(e)]}</span>
          {favorites.has(id) && (
            <span className="badge" aria-label="Favorito">
              ★
            </span>
          )}
        </button>
        {muscle && (
          <button type="button" className="btn tile-toggle" aria-pressed={!!role} aria-label={`${role ? "Quitar" : "Añadir"} ${e.name.es}`} onClick={() => void toggleSelected(id)}>
            {role ? "Quitar" : "Añadir"}
          </button>
        )}
      </li>
    );
  };

  async function toggleSelected(id: string) {
    if (!muscle) return;
    const next = roleOf(id) ? removeEntry(entries, id) : addEntry(entries, id);
    setNotice(await lib.setMuscleExercises(muscle, next));
  }

  return (
    <main className="page page-pad library-page" aria-label="Biblioteca de ejercicios">
      <form role="search" aria-label="Filtros" onSubmit={(e) => e.preventDefault()}>
        <header className="page-head">
          <h1>Ejercicios</h1>
          <div className="search-field">
            <label htmlFor="f-query" className="sr-only">
              Buscar
            </label>
            <input id="f-query" type="search" placeholder="Buscar un ejercicio" value={filters.query ?? ""} onChange={(e) => set({ query: e.target.value || null })} />
          </div>
        </header>
        <ZoneTabs zone={zone} onChange={setZone} />
        <div className="filter-checks">
          <label className="check">
            <input type="checkbox" checked={filters.my_equipment_only} onChange={(e) => set({ my_equipment_only: e.target.checked })} /> Solo con mi material
          </label>
          <label className="check">
            <input type="checkbox" checked={filters.favorites_only} onChange={(e) => set({ favorites_only: e.target.checked })} /> Favoritos
          </label>
          <label className="check">
            <input type="checkbox" checked={filters.flexibility_only} onChange={(e) => set({ flexibility_only: e.target.checked, flexibility_zone: null })} /> Para ganar flexibilidad
          </label>
          {dirty && (
            <button type="button" className="btn-text" onClick={clear}>
              Quitar filtros
            </button>
          )}
        </div>
        {filters.flexibility_only && (
          <div className="segmented flex-zones" role="group" aria-label="Zona de flexibilidad">
            {[null, ...(Object.keys(FLEXIBILITY_ZONE_LABELS) as FlexibilityZone[])].map((z) => (
              <button key={z ?? "all"} type="button" aria-pressed={filters.flexibility_zone === z} onClick={() => set({ flexibility_zone: z })}>
                {z ? FLEXIBILITY_ZONE_LABELS[z] : "Todas"}
              </button>
            ))}
          </div>
        )}
        <details className="fold">
          <summary>Más filtros{extra > 0 ? ` (${extra})` : ""}</summary>
          <div className="filters">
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
            <label className="check">
              <input type="checkbox" checked={filters.custom_only} onChange={(e) => set({ custom_only: e.target.checked })} /> Propios
            </label>
          </div>
        </details>
      </form>

      <div className="gallery">
        <div className="gallery-map">
          <MuscleFilterMap catalog={props.catalog} muscle={muscle} onPick={(m) => set({ muscle_id: m === muscle ? null : m })} />
          <p className="muted small">{muscle ? `Solo ${muscleLabel(muscle).toLowerCase()}. Tócalo otra vez para quitarlo.` : "Toca un músculo para ver sus ejercicios."}</p>
        </div>
        <div>
          {muscle && (
            <details className="fold" data-zone={zoneOfMuscle(muscle)}>
              <summary>
                Los que he elegido para {muscleLabel(muscle).toLowerCase()} ({entries.length})
              </summary>
              <MuscleSelectionEditor
                muscleId={muscle}
                active={library.selection}
                byId={lib.byId}
                coverage={coverage}
                onChange={(next) => lib.setMuscleExercises(muscle, next)}
                onOpen={(id) => setPanel({ kind: "sheet", id })}
              />
            </details>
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
              <button type="button" className="btn" onClick={clear}>
                Limpiar filtros
              </button>{" "}
              <button type="button" className="btn" onClick={() => setPanel({ kind: "form", editing: false })}>
                Crear ejercicio propio
              </button>
            </div>
          ) : (
            <>
              {inPlan.length > 0 && (
                <>
                  <h2 className="ex-group">En tu plan</h2>
                  <ul className="ex-list" aria-label="En tu plan">
                    {inPlan.map(tile)}
                  </ul>
                  <h2 className="ex-group">Todos los demás</h2>
                </>
              )}
              <ul className="ex-list">{(ids ?? []).filter((id) => !inPlan.includes(id)).map(tile)}</ul>
            </>
          )}
          <p>
            <button type="button" className="btn btn-ghost" onClick={() => setPanel({ kind: "form", editing: false })}>
              Crear ejercicio propio
            </button>
          </p>
        </div>
      </div>

      {panel.kind === "sheet" && open && (
        <Layer label={`Ficha: ${open.name.es}`} closeLabel="Cerrar ficha" onClose={() => setPanel({ kind: "none" })}>
          <ExerciseSheet
            key={open.id}
            exercise={open}
            library={library}
            catalog={props.catalog}
            byId={lib.byId}
            favorite={favorites.has(open.id)}
            onFavorite={(f) => void lib.setFavorite(open.id, f).then(setNotice)}
            onOpen={(id) => setPanel({ kind: "sheet", id })}
            onShowOnMap={props.onShowOnMap}
            onEdit={open.origin === "custom" ? () => setPanel({ kind: "form", base: open, editing: true }) : undefined}
            onCopy={open.origin === "custom" ? undefined : () => setPanel({ kind: "form", base: open, editing: false })}
            onArchive={open.origin === "custom" ? (a) => void lib.archiveCustom(open.id, a).then(setNotice) : undefined}
            onOpenCredits={props.onOpenCredits}
          />
        </Layer>
      )}
      {panel.kind === "form" && (
        <Layer label="Ejercicio propio" onClose={() => setPanel(panel.base ? { kind: "sheet", id: panel.base.id } : { kind: "none" })}>
          <div className="layer-form">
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
          </div>
        </Layer>
      )}
    </main>
  );
}
