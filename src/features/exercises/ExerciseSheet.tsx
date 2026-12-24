// Exercise sheet, full screen: the movement on one side; the name, how to do it and other
// exercises to try on the other. Everything else waits in "Más información".
import { useEffect, useState } from "react";
import { api } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseLibrary } from "../../ipc/bindings/ExerciseLibrary";
import type { Participation } from "../../ipc/bindings/Participation";
import type { Prescription } from "../../ipc/bindings/Prescription";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { ZONE_LABELS, zoneOf } from "../../shared/zones";
import { ExerciseDemo } from "./ExerciseDemo";
import { ExerciseFigure } from "./ExerciseFigure";
import { ExerciseStage } from "./ExerciseStage";
import {
  EQUIPMENT_KIND_LABELS,
  formatRange,
  HEALTH_NOTICE,
  isTimed,
  KIND_LABELS,
  LEVEL_LABELS,
  MOBILITY_HINTS,
  muscleLabel,
  PARTICIPATION_DISCLAIMER,
  PARTICIPATION_HINTS,
  PARTICIPATION_LABELS,
  PATTERN_LABELS,
} from "./labels";

const ORDER: Participation[] = ["primary", "secondary", "stabilizer"];
const GOAL_LABEL = { strength: "fuerza", hypertrophy: "hipertrofia", general: "salud general" } as const;

/** Shows the dose the way the exercise is recorded: by time or by repetitions. */
function PrescriptionBlock({ p, timed }: { p: Prescription; timed: boolean }) {
  const reps = timed && p.duration_s ? null : p.reps;
  const duration = timed || !p.reps ? p.duration_s : null;
  const unused = reps ? "duration_s" : "reps";
  return (
    <section aria-labelledby="sheet-rx">
      <h3 id="sheet-rx">{p.rir ? `Series, repeticiones y RIR (orientativo · ${GOAL_LABEL[p.goal]})` : "Cuánto hacer (orientativo)"}</h3>
      <dl className="rx">
        <div>
          <dt>Series</dt>
          <dd>{formatRange(p.sets)}</dd>
        </div>
        {reps && (
          <div>
            <dt>Repeticiones</dt>
            <dd>{formatRange(reps)}</dd>
          </div>
        )}
        {duration && (
          <div>
            <dt>Duración</dt>
            <dd>{formatRange(duration, " s")}</dd>
          </div>
        )}
        {p.rir && (
          <div>
            <dt>RIR</dt>
            <dd>{formatRange(p.rir)}</dd>
          </div>
        )}
      </dl>
      {p.notes.map((n) => (
        <p key={n} className="muted small">
          {n}
        </p>
      ))}
      <details className="sources">
        <summary>Base de cada valor</summary>
        <ul>
          {p.bases.filter((b) => b.field !== unused).map((b) => (
            <li key={b.field}>
              {b.field === "sets" ? "Series" : b.field === "reps" ? "Repeticiones" : b.field === "rir" ? "RIR" : "Duración"}: {b.text}
              {!b.verified && " (sin referencia verificada)"}
            </li>
          ))}
        </ul>
      </details>
    </section>
  );
}

/** Other exercises to try, drawn: easier, harder or similar. */
function Tries(props: { title: string; list: Exercise[]; onOpen: (id: string) => void }) {
  if (props.list.length === 0) return null;
  return (
    <section aria-label={props.title}>
      <h3>{props.title}</h3>
      <ul className="tries">
        {props.list.map((x) => (
          <li key={x.id}>
            <button type="button" className="tile" data-zone={zoneOf(x)} onClick={() => props.onOpen(x.id)}>
              <ExerciseArt exercise={x} decorative />
              <span className="tile-name">{x.name.es}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** How many sessions of the exercise are logged; silent while loading or on failure. */
function SheetHistory(props: { exerciseId: string }) {
  const [sessions, setSessions] = useState<{ id: string; n: number }>();
  useEffect(() => {
    let live = true;
    api.getExerciseProgress(props.exerciseId, null).then(
      (p) => live && setSessions({ id: props.exerciseId, n: p.points.length }),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [props.exerciseId]);
  const n = sessions?.id === props.exerciseId ? sessions.n : 0;
  return (
    <section aria-labelledby="sheet-history">
      <h3 id="sheet-history">Historial de rendimiento</h3>
      <p className="muted small">
        {n > 0
          ? `Lo has hecho en ${n} ${n === 1 ? "sesión" : "sesiones"}. En Progreso puedes ver cómo evoluciona.`
          : "Aún no hay registros de este ejercicio. Aparecerán cuando registres entrenamientos."}
      </p>
    </section>
  );
}

export function ExerciseSheet(props: {
  exercise: Exercise;
  library: ExerciseLibrary;
  catalog: AnatomyCatalog;
  byId: ReadonlyMap<string, Exercise>;
  favorite: boolean;
  onFavorite: (favorite: boolean) => void;
  onOpen: (id: string) => void;
  onShowOnMap?: (id: string) => void;
  onEdit?: () => void;
  onCopy?: () => void;
  onArchive?: (archived: boolean) => void;
  onOpenCredits?: () => void;
}) {
  const { exercise: e, library } = props;
  const zone = zoneOf(e);
  const rx = library.prescriptions.find((p) => p.kind === e.prescription_kind);
  const refs = (ids: string[]) => ids.map((id) => props.byId.get(id)).filter((x): x is Exercise => !!x && !x.deprecated && !x.archived);
  const source = e.source ? library.sources[e.source.id] : undefined;
  return (
    <article className="split exercise-sheet" aria-labelledby="sheet-title" data-zone={zone}>
      <ExerciseStage key={e.id} exercise={e} />
      <div className="split-info">
        <header>
          <h1 id="sheet-title" className="display">
            {e.name.es}
          </h1>
          {e.origin === "custom" ? <p className="muted">Ejercicio propio</p> : <p className="muted">{e.name.en}</p>}
        </header>
        <ul className="pills" aria-label="Datos básicos">
          <li>{ZONE_LABELS[zone]}</li>
          <li>{LEVEL_LABELS[e.level]}</li>
          <li>{e.equipment.map((set) => set.map((k) => EQUIPMENT_KIND_LABELS[k]).join(" + ")).join(" o ")}</li>
        </ul>

        {(e.technique.length > 0 || e.requirements.length > 0 || (e.media?.length ?? 0) > 0 || e.clip) && (
          <ExerciseDemo exercise={e} onOpenCredits={props.onOpenCredits} />
        )}

        <Tries title="Si no puedes, prueba con" list={refs(e.regressions)} onOpen={props.onOpen} />
        <Tries title="Cuando te resulte fácil" list={refs(e.progressions)} onOpen={props.onOpen} />
        <Tries title="Parecidos" list={refs(e.variants)} onOpen={props.onOpen} />

        <div className="sheet-actions">
          <button type="button" className="btn" aria-pressed={props.favorite} onClick={() => props.onFavorite(!props.favorite)}>
            {props.favorite ? "★ Favorito" : "☆ Marcar favorito"}
          </button>
          {props.onEdit && (
            <button type="button" className="btn" onClick={props.onEdit}>
              Editar
            </button>
          )}
          {props.onArchive && (
            <button type="button" className="btn" onClick={() => props.onArchive?.(!e.archived)}>
              {e.archived ? "Restaurar" : "Archivar"}
            </button>
          )}
        </div>

        <details className="more-info">
          <summary>Más información: músculos, series y fuentes</summary>
          {e.description && (
            <section aria-labelledby="sheet-desc">
              <h3 id="sheet-desc">Descripción</h3>
              <p>{e.description}</p>
            </section>
          )}

          <section aria-labelledby="sheet-muscles">
            <h3 id="sheet-muscles">Músculos implicados</h3>
            <ExerciseFigure exercise={e} catalog={props.catalog} />
            {ORDER.map((part) => {
              const ms = e.muscles.filter((m) => m.participation === part);
              if (ms.length === 0) return null;
              return (
                <div key={part} className="muscle-group" data-part={part}>
                  <p className="part-title">
                    <span className={`swatch swatch-${part}`} aria-hidden="true" /> {PARTICIPATION_LABELS[part]}{" "}
                    <span className="muted">· {(zone === "mobility" ? MOBILITY_HINTS : PARTICIPATION_HINTS)[part]}</span>
                  </p>
                  <ul>
                    {ms.map((m) => (
                      <li key={m.muscle_id}>
                        <strong>{muscleLabel(m.muscle_id)}</strong>
                        {m.function && <span className="muted">: {m.function}</span>}
                      </li>
                    ))}
                  </ul>
                </div>
              );
            })}
            <p className="muted small">{PARTICIPATION_DISCLAIMER}</p>
            {props.onShowOnMap && (
              <button type="button" className="btn btn-ghost" onClick={() => props.onShowOnMap?.(e.id)}>
                Ver en el mapa
              </button>
            )}
          </section>

          <dl className="facts facts-inline">
            <div>
              <dt>Patrón</dt>
              <dd>{PATTERN_LABELS[e.pattern]}</dd>
            </div>
            <div>
              <dt>Tipo</dt>
              <dd>{KIND_LABELS[e.prescription_kind]}</dd>
            </div>
          </dl>

          {rx && <PrescriptionBlock p={rx} timed={isTimed(e)} />}
          <p className="muted small" role="note">
            {HEALTH_NOTICE}
          </p>

          <SheetHistory exerciseId={e.id} />

          <section aria-labelledby="sheet-source">
            <h3 id="sheet-source">Fuente</h3>
            {e.source && source ? (
              <p className="small">
                {source} · sección {e.source.locator}
              </p>
            ) : (
              <p className="muted small">Sin fuente verificada.</p>
            )}
          </section>
          {props.onCopy && (
            <button type="button" className="btn btn-ghost" onClick={props.onCopy}>
              Crear una copia propia
            </button>
          )}
        </details>
      </div>
    </article>
  );
}
