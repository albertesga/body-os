import type { ReactNode } from "react";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Coverage } from "../../ipc/bindings/Coverage";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { MuscleRegion } from "../../ipc/bindings/MuscleRegion";
import type { SelectionRole } from "../../ipc/bindings/SelectionRole";
import { COVERAGE_LABELS, ROLE_LABELS } from "../exercises/labels";

const VIEW_LABEL = { anterior: "anterior", posterior: "posterior" } as const;

export function MusclePanel(props: {
  region: MuscleRegion;
  catalog: AnatomyCatalog;
  selected: boolean;
  onToggle: () => void;
  onClose: () => void;
  /** Exercises selected for this muscle; `null` while the library is unavailable. */
  exercises: { id: string; role: SelectionRole; exercise?: Exercise }[] | null;
  coverage: Coverage;
  highlightId: string | null;
  onHighlight: (exerciseId: string | null) => void;
  onOpenLibrary: () => void;
  /** Performance data of the muscle (dashboard); without it the section says so. */
  metrics?: ReactNode;
}) {
  const { region, catalog } = props;
  const group = catalog.groups.find((g) => g.id === region.group_id);
  return (
    <aside className="muscle-panel" aria-labelledby="muscle-panel-title">
      <header className="panel-head">
        <div>
          <p className="eyebrow">{group?.name.es ?? region.group_id}</p>
          <h2 id="muscle-panel-title">{region.common_name.es}</h2>
          <p className="anatomical">{region.anatomical_name}</p>
        </div>
        <button type="button" className="icon-btn" aria-label="Cerrar panel" onClick={props.onClose}>
          ×
        </button>
      </header>

      <button
        type="button"
        className="btn btn-select"
        aria-pressed={props.selected}
        data-selected={props.selected || undefined}
        onClick={props.onToggle}
      >
        <span className="dot" aria-hidden="true" />
        {props.selected ? "Seleccionado" : "No seleccionado"}
      </button>

      <dl className="facts">
        <div>
          <dt>Nombre anatómico</dt>
          <dd>{region.anatomical_name}</dd>
        </div>
        <div>
          <dt>Nombre común</dt>
          <dd>{region.common_name.es}</dd>
        </div>
        <div>
          <dt>Función principal</dt>
          <dd>{region.function}</dd>
        </div>
        <div>
          <dt>Ubicación</dt>
          <dd>{region.location}</dd>
        </div>
        <div>
          <dt>Vista y capa</dt>
          <dd>
            {region.views.map((v) => VIEW_LABEL[v]).join(" y ")} · {region.layer === "deep" ? "profunda" : "superficial"}
          </dd>
        </div>
      </dl>

      <section className="panel-exercises" aria-labelledby="ph-exercises">
        <h3 id="ph-exercises">Ejercicios</h3>
        {props.exercises === null ? (
          <p className="muted">La biblioteca no está disponible.</p>
        ) : (
          <>
            <p className="small">
              Cobertura: <strong data-coverage={props.coverage}>{COVERAGE_LABELS[props.coverage]}</strong>
            </p>
            {props.exercises.length === 0 ? (
              <p className="muted">Sin ejercicios seleccionados.</p>
            ) : (
              <ul className="sel-list">
                {props.exercises.map((x) => (
                  <li key={x.id}>
                    <button
                      type="button"
                      className="link-text"
                      aria-pressed={props.highlightId === x.id}
                      onClick={() => props.onHighlight(props.highlightId === x.id ? null : x.id)}
                    >
                      {x.exercise?.name.es ?? "Ejercicio no disponible"}
                    </button>
                    <span className="tag tag-role">{ROLE_LABELS[x.role]}</span>
                  </li>
                ))}
              </ul>
            )}
            <button type="button" className="btn" onClick={props.onOpenLibrary}>
              Ver ejercicios
            </button>
          </>
        )}
      </section>
      {props.metrics ?? (
        <section className="placeholder" aria-labelledby="ph-metrics">
          <h3 id="ph-metrics">Métricas</h3>
          <p className="muted">Aún no hay métricas para este músculo.</p>
        </section>
      )}

      <details className="sources">
        <summary>Fuentes</summary>
        <ul>
          {region.sources.map((s) => (
            <li key={s}>{catalog.sources[s] ?? s}</li>
          ))}
        </ul>
      </details>
    </aside>
  );
}
