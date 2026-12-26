import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AttemptInput } from "../../ipc/bindings/AttemptInput";
import type { GripType } from "../../ipc/bindings/GripType";
import type { MeasurementSource } from "../../ipc/bindings/MeasurementSource";
import type { MetricSpec } from "../../ipc/bindings/MetricSpec";
import type { RecordOutcome } from "../../ipc/bindings/RecordOutcome";
import type { Side } from "../../ipc/bindings/Side";
import type { StopReason } from "../../ipc/bindings/StopReason";
import type { TimingMethod } from "../../ipc/bindings/TimingMethod";
import { parseNumber } from "../../shared/units";
import {
  EVIDENCE_LABELS, EXTRA_LABELS, GRIP_LABELS, SIDE_LABELS, SOURCE_LABELS, STOP_LABELS, TIMING_LABELS, UNIT_LABELS, nowTime, toUtcInstant,
} from "./labels";

type Row = { value: string; load: string; reps: string; rir: string; valid: boolean; stop: StopReason | "" };
const emptyRow = (): Row => ({ value: "", load: "", reps: "", rir: "", valid: true, stop: "" });

const num = (t: string) => {
  const n = parseNumber(t);
  return n === undefined ? NaN : n;
};

/** Manual entry of one result. Rust validates everything again and scores it. */
export function ResultForm(props: {
  spec: MetricSpec;
  today: string;
  supersedes?: number | null;
  /** Day of the corrected result: a correction keeps it. */
  correctionDay?: string;
  /** Editable default from the profile. */
  defaultBodyMassKg?: number | null;
  stopText: string;
  onSaved: (o: RecordOutcome) => void;
  onCancel: () => void;
}) {
  const { spec } = props;
  const sides: Side[] = spec.per_side ? ["right", "left"] : ["none"];
  const initial = spec.attempts?.min ?? 1;
  const max = spec.attempts?.max ?? 1;
  const [rows, setRows] = useState<Record<string, Row[]>>(() =>
    Object.fromEntries(sides.map((s) => [s, Array.from({ length: initial }, emptyRow)])),
  );
  const [day, setDay] = useState(props.correctionDay ?? props.today);
  const [time, setTime] = useState(nowTime());
  const [source, setSource] = useState<MeasurementSource>(spec.measurement_sources[0] ?? "field");
  const [bodyMass, setBodyMass] = useState(props.defaultBodyMassKg != null ? String(props.defaultBodyMassKg).replace(".", ",") : "");
  const [extLoad, setExtLoad] = useState("");
  const [grip, setGrip] = useState<GripType | "">("");
  const [timing, setTiming] = useState<TimingMethod | "">("");
  const [warmup, setWarmup] = useState(false);
  const [sleep, setSleep] = useState("");
  const [hard24, setHard24] = useState(false);
  const [discomfort, setDiscomfort] = useState("");
  const [area, setArea] = useState("");
  const [surface, setSurface] = useState("");
  const [notes, setNotes] = useState("");
  const [clean, setClean] = useState(false);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const isLoad = spec.kind === "load-reps";
  const unit = UNIT_LABELS[spec.display_unit];
  const has = (e: MetricSpec["extras"][number]) => spec.extras.includes(e);

  const setRow = (side: string, i: number, patch: Partial<Row>) =>
    setRows((r) => ({ ...r, [side]: r[side]!.map((x, j) => (j === i ? { ...x, ...patch } : x)) }));

  const submit = async () => {
    setError(undefined);
    if (spec.kind === "reps" && !clean) {
      setError("Confirma que las repeticiones son limpias, con rango consistente y sin balanceo.");
      return;
    }
    const toAttempt = (r: Row): AttemptInput => ({
      value: isLoad || r.value.trim() === "" ? null : num(r.value),
      valid: r.valid && r.stop !== "symptoms" && r.stop !== "pain",
      stop_reason: r.stop === "" ? null : r.stop,
      load_kg: isLoad ? num(r.load) : null,
      reps: isLoad ? num(r.reps) : null,
      rir: isLoad && r.rir.trim() !== "" ? num(r.rir) : null,
    });
    const opt = (t: string) => (t.trim() === "" ? null : num(t));
    setBusy(true);
    try {
      const out = await api.recordAssessmentResult(
        {
          metric_id: spec.id,
          performed_at: toUtcInstant(day, time),
          performed_on: day,
          measurement_source: source,
          sides: sides.map((s) => ({ side: s, attempts: rows[s]!.map(toAttempt) })),
          body_mass_kg: has("body-mass") ? opt(bodyMass) : null,
          external_load_kg: has("external-load") ? opt(extLoad) : null,
          grip_type: has("grip-type") && grip !== "" ? grip : null,
          timing_method: has("timing-method") && timing !== "" ? timing : null,
          conditions: {
            local_time: time,
            warmup_done: warmup,
            surface_or_equipment: surface || null,
            sleep_quality: opt(sleep),
            hard_training_24h: hard24,
            discomfort: opt(discomfort),
            discomfort_area: area || null,
            notes: notes || null,
          },
        },
        props.today,
        props.supersedes ?? null,
      );
      props.onSaved(out);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="result-form"
      aria-label={props.supersedes ? "Corregir resultado" : "Registrar resultado"}
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <p className="muted small">
        Clase de evidencia: <span className={`tag tag-class-${spec.evidence_class}`}>{EVIDENCE_LABELS[spec.evidence_class]}</span>
      </p>
      {props.supersedes ? (
        <p className="banner banner-warn small">Corrección: se guardará un resultado nuevo y el anterior quedará como "corregido", sin borrarse.</p>
      ) : spec.intensity !== "non-fatiguing" ? (
        <p className="banner banner-warn small">{props.stopText}</p>
      ) : null}
      <div className="inline-form">
        <div className="field">
          <label htmlFor="r-day">Fecha</label>
          <input id="r-day" type="date" value={day} max={props.today} disabled={props.correctionDay !== undefined} onChange={(e) => setDay(e.target.value)} />
        </div>
        <div className="field">
          <label htmlFor="r-time">Hora</label>
          <input id="r-time" type="time" value={time} onChange={(e) => setTime(e.target.value)} />
        </div>
        {!isLoad && spec.measurement_sources.length > 1 && (
          <div className="field">
            <label htmlFor="r-source">Origen</label>
            <select id="r-source" value={source} onChange={(e) => setSource(e.target.value as MeasurementSource)}>
              {spec.measurement_sources.map((s) => <option key={s} value={s}>{SOURCE_LABELS[s]}</option>)}
            </select>
          </div>
        )}
      </div>
      {sides.map((s) => (
        <fieldset key={s} className="group attempts">
          <legend>{SIDE_LABELS[s] || "Intentos"}</legend>
          {rows[s]!.map((r, i) => {
            const n = `${SIDE_LABELS[s] ? `${SIDE_LABELS[s]} ` : ""}intento ${i + 1}`;
            return (
              <div key={i} className="attempt-row">
                {isLoad ? (
                  <>
                    <input aria-label={`Carga (kg), ${n}`} inputMode="decimal" value={r.load} onChange={(e) => setRow(s, i, { load: e.target.value })} placeholder="kg" />
                    <input aria-label={`Repeticiones, ${n}`} inputMode="numeric" value={r.reps} onChange={(e) => setRow(s, i, { reps: e.target.value })} placeholder="reps" />
                    <input aria-label={`RIR, ${n}`} inputMode="numeric" value={r.rir} onChange={(e) => setRow(s, i, { rir: e.target.value })} placeholder="RIR" />
                  </>
                ) : (
                  <input aria-label={`Valor (${unit}), ${n}`} inputMode="decimal" value={r.value} onChange={(e) => setRow(s, i, { value: e.target.value })} placeholder={unit} />
                )}
                <label className="check">
                  <input type="checkbox" checked={r.valid} onChange={(e) => setRow(s, i, { valid: e.target.checked })} /> Válido
                </label>
                <select aria-label={`Motivo de parada, ${n}`} value={r.stop} onChange={(e) => setRow(s, i, { stop: e.target.value as StopReason | "" })}>
                  <option value="">Sin incidencias</option>
                  {(Object.keys(STOP_LABELS) as StopReason[]).map((k) => <option key={k} value={k}>{STOP_LABELS[k]}</option>)}
                </select>
              </div>
            );
          })}
          {rows[s]!.length < max && (
            <button type="button" className="btn btn-ghost small" onClick={() => setRows((x) => ({ ...x, [s]: [...x[s]!, emptyRow()] }))}>
              Añadir intento
            </button>
          )}
        </fieldset>
      ))}
      {isLoad && <p className="muted small">Serie estandarizada: termina con 1–2 repeticiones en reserva. No hace falta llegar al fallo.</p>}
      {spec.extras.length > 0 && (
        <div className="inline-form">
          {has("body-mass") && (
            <div className="field">
              <label htmlFor="r-bm">{EXTRA_LABELS["body-mass"]}</label>
              <input id="r-bm" inputMode="decimal" value={bodyMass} onChange={(e) => setBodyMass(e.target.value)} />
            </div>
          )}
          {has("external-load") && (
            <div className="field">
              <label htmlFor="r-ext">{EXTRA_LABELS["external-load"]}</label>
              <input id="r-ext" inputMode="decimal" value={extLoad} onChange={(e) => setExtLoad(e.target.value)} placeholder="0" />
            </div>
          )}
          {has("grip-type") && (
            <div className="field">
              <label htmlFor="r-grip">{EXTRA_LABELS["grip-type"]}</label>
              <select id="r-grip" value={grip} onChange={(e) => setGrip(e.target.value as GripType | "")}>
                <option value="">—</option>
                {(Object.keys(GRIP_LABELS) as GripType[]).map((g) => <option key={g} value={g}>{GRIP_LABELS[g]}</option>)}
              </select>
            </div>
          )}
          {has("timing-method") && (
            <div className="field">
              <label htmlFor="r-timing">{EXTRA_LABELS["timing-method"]}</label>
              <select id="r-timing" value={timing} onChange={(e) => setTiming(e.target.value as TimingMethod | "")}>
                <option value="">—</option>
                {(Object.keys(TIMING_LABELS) as TimingMethod[]).map((g) => <option key={g} value={g}>{TIMING_LABELS[g]}</option>)}
              </select>
            </div>
          )}
        </div>
      )}
      {spec.kind === "reps" && (
        <label className="check">
          <input type="checkbox" checked={clean} onChange={(e) => setClean(e.target.checked)} /> Repeticiones limpias, rango consistente y sin balanceo
        </label>
      )}
      <details className="conditions">
        <summary>Condiciones de la prueba</summary>
        <div className="inline-form">
          <label className="check"><input type="checkbox" checked={warmup} onChange={(e) => setWarmup(e.target.checked)} /> Calentamiento hecho</label>
          <label className="check"><input type="checkbox" checked={hard24} onChange={(e) => setHard24(e.target.checked)} /> Entrenamiento intenso en las 24 h previas</label>
          <div className="field">
            <label htmlFor="r-sleep">Sueño anoche (1–5)</label>
            <input id="r-sleep" inputMode="numeric" value={sleep} onChange={(e) => setSleep(e.target.value)} />
          </div>
          <div className="field">
            <label htmlFor="r-disc">Molestias (0–10)</label>
            <input id="r-disc" inputMode="numeric" value={discomfort} onChange={(e) => setDiscomfort(e.target.value)} />
          </div>
          <div className="field">
            <label htmlFor="r-area">Zona de la molestia</label>
            <input id="r-area" value={area} onChange={(e) => setArea(e.target.value)} />
          </div>
          <div className="field">
            <label htmlFor="r-surface">Superficie o material</label>
            <input id="r-surface" value={surface} onChange={(e) => setSurface(e.target.value)} />
          </div>
          <div className="field grow">
            <label htmlFor="r-notes">Notas</label>
            <input id="r-notes" value={notes} onChange={(e) => setNotes(e.target.value)} />
          </div>
        </div>
      </details>
      <div className="form-actions">
        {error && <p className="banner banner-error" role="alert">{error}</p>}
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>Cancelar</button>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {props.supersedes ? "Guardar corrección" : "Guardar resultado"}
        </button>
      </div>
    </form>
  );
}
