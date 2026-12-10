import { useState } from "react";
import type { ExerciseProgress } from "../../ipc/bindings/ExerciseProgress";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { formatNumber, toDisplay } from "../../shared/units";
import { E1RM_EXCLUSION_LABELS } from "../workout/labels";

// Two series on one kg axis (dataviz skill: one axis, legend + direct labels,
// estimate dashed). Colors validated for the dark surface (#111419) with the
// dataviz palette validator: lightness band, CVD ΔE 12.2, contrast ≥3:1.
const LOAD_COLOR = "#1fa98e";
const E1RM_COLOR = "#d0802a";
const W = 640;
const H = 240;
const PAD = { l: 48, r: 96, t: 16, b: 28 };

/** Round tick step: 1, 2, 2.5 or 5 × 10^k. */
export function niceStep(raw: number): number {
  const p = 10 ** Math.floor(Math.log10(raw));
  const m = raw / p;
  return (m <= 1 ? 1 : m <= 2 ? 2 : m <= 2.5 ? 2.5 : m <= 5 ? 5 : 10) * p;
}

type Series = { name: string; color: string; dashed: boolean; values: (number | null)[] };

export function ProgressChart(props: { progress: ExerciseProgress; unit: WeightUnit }) {
  const { progress: p, unit } = props;
  const [hover, setHover] = useState<number | null>(null);
  const pts = p.points;
  const series: Series[] = p.external_load
    ? [
        { name: "Mejor carga", color: LOAD_COLOR, dashed: false, values: pts.map((x) => (x.best_load_kg === null ? null : toDisplay(x.best_load_kg, unit))) },
        { name: "1RM estimado", color: E1RM_COLOR, dashed: true, values: pts.map((x) => (x.e1rm_kg === null ? null : toDisplay(x.e1rm_kg, unit))) },
      ]
    : [{ name: "Máx. repeticiones", color: LOAD_COLOR, dashed: false, values: pts.map((x) => x.max_reps) }];
  const all = series.flatMap((s) => s.values.filter((v): v is number => v !== null));
  if (pts.length === 0 || all.length === 0) return <p className="muted">Sin registros de este ejercicio.</p>;
  const lo = Math.min(...all);
  const hi = Math.max(...all);
  const step = niceStep((hi - lo || Math.max(1, hi * 0.1)) / 3);
  const y0 = Math.max(0, Math.floor(lo / step) * step - (lo % step === 0 ? step : 0));
  const y1 = Math.ceil(hi / step) * step + (hi % step === 0 ? step : 0);
  const x = (i: number) => PAD.l + (pts.length === 1 ? (W - PAD.l - PAD.r) / 2 : (i * (W - PAD.l - PAD.r)) / (pts.length - 1));
  const y = (v: number) => PAD.t + (1 - (v - y0) / (y1 - y0)) * (H - PAD.t - PAD.b);
  const ticks: number[] = [];
  for (let t = y0; t <= y1 + step / 2; t += step) ticks.push(Math.round(t * 100) / 100);
  const date = (s: string) => new Date(s).toLocaleDateString("es-ES", { day: "numeric", month: "short" });
  const h = hover === null ? null : pts[hover];

  return (
    <figure className="chart">
      <figcaption>
        {p.external_load ? `Carga y 1RM estimado por sesión (${unit})` : "Repeticiones máximas por sesión"}
        {series.length > 1 && (
          <span className="legend">
            {series.map((s) => (
              <span key={s.name} className="legend-item">
                <svg width="22" height="8" aria-hidden="true">
                  <line x1="0" y1="4" x2="22" y2="4" stroke={s.color} strokeWidth="2" strokeDasharray={s.dashed ? "5 4" : undefined} />
                </svg>
                {s.name}
              </span>
            ))}
          </span>
        )}
      </figcaption>
      <div className="chart-wrap">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          role="img"
          aria-label={`Gráfico de progreso con ${pts.length} sesiones; los datos están en la tabla`}
          onMouseLeave={() => setHover(null)}
          onMouseMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            const px = ((e.clientX - r.left) / r.width) * W;
            let best = 0;
            pts.forEach((_, i) => {
              if (Math.abs(x(i) - px) < Math.abs(x(best) - px)) best = i;
            });
            setHover(best);
          }}
        >
          {ticks.map((t) => (
            <g key={t}>
              <line x1={PAD.l} x2={W - PAD.r} y1={y(t)} y2={y(t)} stroke="var(--line)" strokeWidth="1" />
              <text x={PAD.l - 6} y={y(t) + 4} textAnchor="end" className="chart-axis">
                {formatNumber(Math.round(t * 10) / 10)}
              </text>
            </g>
          ))}
          {pts.map((pt, i) =>
            i === 0 || i === pts.length - 1 ? (
              <text key={pt.session_id} x={x(i)} y={H - 8} textAnchor="middle" className="chart-axis">
                {date(pt.started_at)}
              </text>
            ) : null,
          )}
          {hover !== null && <line x1={x(hover)} x2={x(hover)} y1={PAD.t} y2={H - PAD.b} stroke="var(--text-faint)" strokeWidth="1" />}
          {series.map((s) => {
            const coords = s.values.map((v, i) => (v === null ? null : ([x(i), y(v)] as const)));
            const d = coords.reduce((acc, c, i) => (c ? `${acc}${acc && coords[i - 1] ? "L" : "M"}${c[0]},${c[1]}` : acc), "");
            const lastIdx = coords.map((c, i) => (c ? i : -1)).filter((i) => i >= 0).pop();
            const last = lastIdx !== undefined ? coords[lastIdx] : null;
            return (
              <g key={s.name}>
                <path d={d} fill="none" stroke={s.color} strokeWidth="2" strokeDasharray={s.dashed ? "6 5" : undefined} />
                {coords.map((c, i) => (c ? <circle key={i} cx={c[0]} cy={c[1]} r={4} fill={s.color} stroke="var(--bg-elev)" strokeWidth="2" /> : null))}
                {last && series.length > 1 && (
                  <text x={last[0] + 8} y={last[1] + 4} className="chart-label">
                    {s.name}
                  </text>
                )}
              </g>
            );
          })}
        </svg>
        {h && (
          <div className="chart-tip" role="status">
            <strong>{date(h.started_at)}</strong>
            {p.external_load ? (
              <>
                <span>Mejor carga: {h.best_load_kg !== null ? `${formatNumber(toDisplay(h.best_load_kg, unit))} ${unit} × ${h.best_load_reps ?? "—"}` : "—"}</span>
                <span>1RM estimado: {h.e1rm_kg !== null ? `≈ ${formatNumber(toDisplay(h.e1rm_kg, unit))} ${unit}` : h.e1rm_excluded ? E1RM_EXCLUSION_LABELS[h.e1rm_excluded] : "—"}</span>
              </>
            ) : (
              <span>Máx. repeticiones: {h.max_reps ?? "—"}</span>
            )}
          </div>
        )}
      </div>
    </figure>
  );
}
