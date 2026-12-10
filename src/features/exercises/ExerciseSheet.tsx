// Detailed exercise sheet: image, muscles by participation, technique, prescription,
// variants and (when it exists) performance history.
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseLibrary } from "../../ipc/bindings/ExerciseLibrary";
import type { Participation } from "../../ipc/bindings/Participation";
import type { Prescription } from "../../ipc/bindings/Prescription";
import { ExerciseFigure } from "./ExerciseFigure";
import {
  EQUIPMENT_KIND_LABELS,
  formatRange,
  HEALTH_NOTICE,
  KIND_LABELS,
  LEVEL_LABELS,
  muscleLabel,
  PARTICIPATION_DISCLAIMER,
  PARTICIPATION_HINTS,
  PARTICIPATION_LABELS,
  PATTERN_LABELS,
} from "./labels";

const ORDER: Participation[] = ["primary", "secondary", "stabilizer"];
const GOAL_LABEL = { strength: "fuerza", hypertrophy: "hipertrofia", general: "salud general" } as const;

function PrescriptionBlock({ p }: { p: Prescription }) {
  return (
    <section aria-labelledby="sheet-rx">
      <h3 id="sheet-rx">Series, repeticiones y RIR (orientativo · {GOAL_LABEL[p.goal]})</h3>
      <dl className="rx">
        <div>
          <dt>Series</dt>
          <dd>{formatRange(p.sets)}</dd>
        </div>
        {p.reps && (
          <div>
            <dt>Repeticiones</dt>
            <dd>{formatRange(p.reps)}</dd>
          </div>
        )}
        {p.duration_s && (
          <div>
            <dt>Duración</dt>
            <dd>{formatRange(p.duration_s, " s")}</dd>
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
          {p.bases.map((b) => (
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
  onArchive?: (archived: boolean) => void;
  onClose: () => void;
}) {
  const { exercise: e, library } = props;
  const rx = library.prescriptions.find((p) => p.kind === e.prescription_kind);
  const refs = (ids: string[]) => ids.map((id) => props.byId.get(id)).filter((x): x is Exercise => !!x && !x.deprecated && !x.archived);
  const rel: [string, Exercise[]][] = [
    ["Progresiones", refs(e.progressions)],
    ["Regresiones", refs(e.regressions)],
    ["Variantes", refs(e.variants)],
  ];
  const source = e.source ? library.sources[e.source.id] : undefined;
  return (
    <article className="sheet" aria-labelledby="sheet-title">
      <header className="panel-head">
        <div>
          <p className="eyebrow">{e.origin === "custom" ? "Ejercicio propio" : "Biblioteca"}</p>
          <h2 id="sheet-title">{e.name.es}</h2>
          {e.origin === "catalog" && <p className="anatomical">{e.name.en}</p>}
        </div>
        <button type="button" className="icon-btn" aria-label="Cerrar ficha" onClick={props.onClose}>
          ×
        </button>
      </header>

      <div className="sheet-actions">
        <button type="button" className="btn" aria-pressed={props.favorite} onClick={() => props.onFavorite(!props.favorite)}>
          {props.favorite ? "★ Favorito" : "☆ Marcar favorito"}
        </button>
        {props.onShowOnMap && (
          <button type="button" className="btn" onClick={() => props.onShowOnMap?.(e.id)}>
            Ver en el mapa
          </button>
        )}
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

      <ExerciseFigure exercise={e} catalog={props.catalog} />

      <dl className="facts facts-inline">
        <div>
          <dt>Patrón</dt>
          <dd>{PATTERN_LABELS[e.pattern]}</dd>
        </div>
        <div>
          <dt>Dificultad</dt>
          <dd>{LEVEL_LABELS[e.level]}</dd>
        </div>
        <div>
          <dt>Tipo</dt>
          <dd>{KIND_LABELS[e.prescription_kind]}</dd>
        </div>
        <div>
          <dt>Equipamiento</dt>
          <dd>{e.equipment.map((set) => set.map((k) => EQUIPMENT_KIND_LABELS[k]).join(" + ")).join(" o ")}</dd>
        </div>
      </dl>

      {e.description && (
        <section aria-labelledby="sheet-desc">
          <h3 id="sheet-desc">Descripción</h3>
          <p>{e.description}</p>
        </section>
      )}

      <section aria-labelledby="sheet-muscles">
        <h3 id="sheet-muscles">Músculos implicados</h3>
        {ORDER.map((part) => {
          const ms = e.muscles.filter((m) => m.participation === part);
          if (ms.length === 0) return null;
          return (
            <div key={part} className="muscle-group" data-part={part}>
              <p className="part-title">
                <span className={`swatch swatch-${part}`} aria-hidden="true" /> {PARTICIPATION_LABELS[part]} <span className="muted">· {PARTICIPATION_HINTS[part]}</span>
              </p>
              <ul>
                {ms.map((m) => (
                  <li key={m.muscle_id}>
                    <strong>{muscleLabel(m.muscle_id)}</strong>
                    {m.function && <span className="muted"> — {m.function}</span>}
                  </li>
                ))}
              </ul>
            </div>
          );
        })}
        <p className="muted small">{PARTICIPATION_DISCLAIMER}</p>
      </section>

      {e.technique.length > 0 && (
        <section aria-labelledby="sheet-tech">
          <h3 id="sheet-tech">Técnica</h3>
          <ol>
            {e.technique.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ol>
        </section>
      )}
      {e.requirements.length > 0 && (
        <section aria-labelledby="sheet-req">
          <h3 id="sheet-req">Requisitos técnicos</h3>
          <ul>
            {e.requirements.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ul>
        </section>
      )}

      {rx && <PrescriptionBlock p={rx} />}
      <p className="muted small" role="note">
        {HEALTH_NOTICE}
      </p>

      {rel.some(([, list]) => list.length > 0) && (
        <section aria-labelledby="sheet-rel">
          <h3 id="sheet-rel">Progresiones, regresiones y variantes</h3>
          {rel.map(([title, list]) =>
            list.length === 0 ? null : (
              <p key={title} className="rel">
                <span className="muted">{title}:</span>{" "}
                {list.map((x) => (
                  <button key={x.id} type="button" className="link-text" onClick={() => props.onOpen(x.id)}>
                    {x.name.es}
                  </button>
                ))}
              </p>
            ),
          )}
        </section>
      )}

      <section aria-labelledby="sheet-history">
        <h3 id="sheet-history">Historial de rendimiento</h3>
        <p className="muted small">Aún no hay registros de este ejercicio. Aparecerán cuando registres entrenamientos.</p>
      </section>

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
    </article>
  );
}
