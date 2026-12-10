import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { Direction } from "../../ipc/bindings/Direction";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { Intensity } from "../../ipc/bindings/Intensity";
import type { MetricCategory } from "../../ipc/bindings/MetricCategory";
import { CATEGORIES, INTENSITY_LABELS, UNIT_LABELS } from "./labels";

/** Create or edit (new version of) a personal metric. Unit, direction and sides are fixed once created. */
export function CustomMetricForm(props: { existing?: CustomMetric | null; initialCategory?: MetricCategory; onSaved: (m: CustomMetric) => void; onCancel: () => void }) {
  const e = props.existing ?? null;
  const [name, setName] = useState(e?.name ?? "");
  const [category, setCategory] = useState<MetricCategory>(e?.category ?? props.initialCategory ?? "skills-calisthenics");
  const [unit, setUnit] = useState<DisplayUnit>(e?.display_unit ?? "reps");
  const [direction, setDirection] = useState<Direction>(e?.direction ?? "higher-better");
  const [perSide, setPerSide] = useState(e?.per_side ?? false);
  const [intensity, setIntensity] = useState<Intensity>(e?.intensity ?? "submax");
  const [protocol, setProtocol] = useState(e?.protocol ?? "");
  const [notes, setNotes] = useState(e?.notes ?? "");
  const [error, setError] = useState<string>();
  const save = async () => {
    try {
      props.onSaved(
        await api.saveCustomMetric(e?.id ?? null, {
          name, category, display_unit: unit, direction, per_side: perSide, intensity, protocol: protocol || null, notes: notes || null,
        }),
      );
    } catch (x) {
      setError(errorMessage(x));
    }
  };
  const archive = async () => {
    if (!e) return;
    try {
      props.onSaved(await api.setCustomMetricArchived(e.id, !e.archived));
    } catch (x) {
      setError(errorMessage(x));
    }
  };
  return (
    <aside className="library-side" aria-label={e ? "Editar métrica propia" : "Nueva métrica propia"}>
      <h2>{e ? "Editar métrica propia" : "Nueva métrica propia"}</h2>
      <p className="muted small">Las métricas propias son siempre "personales": sin datos de fiabilidad. Editar crea una versión nueva y los resultados anteriores conservan la suya.</p>
      <div className="field"><label htmlFor="c-name">Nombre</label><input id="c-name" value={name} onChange={(x) => setName(x.target.value)} /></div>
      <div className="field">
        <label htmlFor="c-cat">Categoría</label>
        <select id="c-cat" value={category} onChange={(x) => setCategory(x.target.value as MetricCategory)}>
          {CATEGORIES.map((c) => <option key={c.id} value={c.id}>{c.letter}. {c.label}</option>)}
        </select>
      </div>
      <div className="field">
        <label htmlFor="c-unit">Unidad</label>
        <select id="c-unit" value={unit} disabled={!!e} onChange={(x) => setUnit(x.target.value as DisplayUnit)}>
          {(Object.keys(UNIT_LABELS) as DisplayUnit[]).map((u) => <option key={u} value={u}>{UNIT_LABELS[u]}</option>)}
        </select>
      </div>
      <div className="field">
        <label htmlFor="c-dir">Sentido de mejora</label>
        <select id="c-dir" value={direction} disabled={!!e} onChange={(x) => setDirection(x.target.value as Direction)}>
          <option value="higher-better">Más es mejor</option>
          <option value="lower-better">Menos es mejor</option>
          <option value="neutral">Neutro</option>
        </select>
      </div>
      <label className="check"><input type="checkbox" checked={perSide} disabled={!!e} onChange={(x) => setPerSide(x.target.checked)} /> Se mide por lado</label>
      <div className="field">
        <label htmlFor="c-int">Intensidad</label>
        <select id="c-int" value={intensity} onChange={(x) => setIntensity(x.target.value as Intensity)}>
          {(Object.keys(INTENSITY_LABELS) as Intensity[]).map((i) => <option key={i} value={i}>{INTENSITY_LABELS[i]}</option>)}
        </select>
      </div>
      <div className="field"><label htmlFor="c-proto">Protocolo</label><textarea id="c-proto" value={protocol} onChange={(x) => setProtocol(x.target.value)} /></div>
      <div className="field"><label htmlFor="c-notes">Notas</label><textarea id="c-notes" value={notes} onChange={(x) => setNotes(x.target.value)} /></div>
      {error && <p className="banner banner-error" role="alert">{error}</p>}
      <div className="form-actions">
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>Cancelar</button>
        {e && <button type="button" className="btn" onClick={() => void archive()}>{e.archived ? "Recuperar" : "Archivar"}</button>}
        <button type="button" className="btn btn-primary" onClick={() => void save()}>Guardar</button>
      </div>
    </aside>
  );
}
