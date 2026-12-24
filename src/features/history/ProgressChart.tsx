import { useState } from "react";
import type { ExerciseProgress } from "../../ipc/bindings/ExerciseProgress";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { ExercisePoint } from "../../ipc/bindings/ExercisePoint";
import { formatNumber, toDisplay } from "../../shared/units";
import { E1RM_EXCLUSION_LABELS } from "../workout/labels";

// One axis per chart (dataviz skill): load and its estimate share the kg axis, with legend
// and direct labels and the estimate dashed; repetitions, seconds and added load go apart.
// Hollow points are marks written by hand. Blue and orange on white: contrast ≥3:1
// (zones.test.ts).
export const LOAD_COLOR = "#1456c8";
export const E1RM_COLOR = "#c2570c";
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

/** Load with its estimate, repetitions or seconds, as the exercise is recorded; in the last
 * two, the added load goes in a chart of its own when there is enough of it. */
export function ProgressChart(props: { progress: ExerciseProgress; unit: WeightUnit }) {
  const { progress: p, unit } = props;
  const pts = p.points;
  const load = (x: ExercisePoint) => `${formatNumber(toDisplay(x.best_load_kg ?? 0, unit))} ${unit}${x.best_load_reps ? ` × ${x.best_load_reps}` : ""}`;
  if (p.kind === "load")
    return (
      <Chart
        title={`Carga y 1RM estimado (${unit})`}
        points={pts}
        series={[
          { name: "Mejor carga", color: LOAD_COLOR, dashed: false, values: pts.map((x) => (x.best_load_kg === null ? null : toDisplay(x.best_load_kg, unit))) },
          { name: "1RM estimado", color: E1RM_COLOR, dashed: true, values: pts.map((x) => (x.e1rm_kg === null ? null : toDisplay(x.e1rm_kg, unit))) },
        ]}
        tip={(x) => [
          `Mejor carga: ${x.best_load_kg !== null ? load(x) : "—"}`,
          `1RM estimado: ${x.e1rm_kg !== null ? `≈ ${formatNumber(toDisplay(x.e1rm_kg, unit))} ${unit}` : x.e1rm_excluded ? E1RM_EXCLUSION_LABELS[x.e1rm_excluded] : "—"}`,
        ]}
      />
    );
  const timed = p.kind === "duration";
  const weighted = pts.filter((x) => x.best_load_kg !== null);
  // Repetitions done only with added load go in the other chart: here they would look like a drop.
  const free = timed ? pts : pts.filter((x) => x.best_load_kg === null || x.best_load_reps !== x.max_reps);
  return (
    <>
      {(free.length > 0 || weighted.length === 0) && (
        <Chart
          title={timed ? "Segundos de la mejor serie" : "Repeticiones de la mejor serie"}
          points={free}
          series={[{ name: timed ? "Segundos" : "Repeticiones", color: LOAD_COLOR, dashed: false, values: free.map((x) => (timed ? x.max_duration_s : x.max_reps)) }]}
          tip={(x) => [timed ? `${x.max_duration_s ?? "—"} segundos` : `${x.max_reps ?? "—"} repeticiones`]}
        />
      )}
      {(weighted.length > 1 || (weighted.length > 0 && free.length === 0)) && (
        <Chart
          title={`Peso añadido (${unit})`}
          points={weighted}
          series={[{ name: "Peso añadido", color: LOAD_COLOR, dashed: false, values: weighted.map((x) => toDisplay(x.best_load_kg ?? 0, unit)) }]}
          tip={(x) => [load(x)]}
        />
      )}
    </>
  );
}

function Chart(props: { title: string; points: ExercisePoint[]; series: Series[]; tip: (point: ExercisePoint) => string[] }) {
  const { points: pts, series } = props;
  const [hover, setHover] = useState<number | null>(null);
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
  const byHand = pts.some((x) => x.session_id === null);

  const point = (i: number, [cx, cy]: readonly [number, number], color: string) =>
    pts[i]?.session_id === null ? (
      <circle key={i} cx={cx} cy={cy} r={4.5} fill="var(--bg-elev)" stroke={color} strokeWidth="2" />
    ) : (
      <circle key={i} cx={cx} cy={cy} r={4} fill={color} stroke="var(--bg-elev)" strokeWidth="2" />
    );

  return (
    <figure className="chart">
      <figcaption>
        {props.title}
        {(series.length > 1 || byHand) && (
          <span className="legend">
            {series.length > 1 &&
              series.map((s) => (
                <span key={s.name} className="legend-item">
                  <svg width="22" height="8" aria-hidden="true">
                    <line x1="0" y1="4" x2="22" y2="4" stroke={s.color} strokeWidth="2" strokeDasharray={s.dashed ? "5 4" : undefined} />
                  </svg>
                  {s.name}
                </span>
              ))}
            {byHand && (
              <span className="legend-item">
                <svg width="12" height="12" aria-hidden="true">
                  <circle cx="6" cy="6" r="4" fill="var(--bg-elev)" stroke={LOAD_COLOR} strokeWidth="2" />
                </svg>
                Marca apuntada
              </span>
            )}
          </span>
        )}
      </figcaption>
      <div className="chart-wrap">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          role="img"
          aria-label={`Gráfico de progreso con ${pts.length} ${pts.length === 1 ? "registro" : "registros"}: ${props.title.toLowerCase()}`}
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
              <text key={i} x={x(i)} y={H - 8} textAnchor="middle" className="chart-axis">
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
                {coords.map((c, i) => c && point(i, c, s.color))}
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
            {h.session_id === null && <span>Marca apuntada</span>}
            {props.tip(h).map((line) => (
              <span key={line}>{line}</span>
            ))}
          </div>
        )}
      </div>
    </figure>
  );
}
