import { useState } from "react";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { SeriesPoint } from "../../ipc/bindings/SeriesPoint";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { KG_PER_LB, formatNumber } from "../../shared/units";
import { UNIT_LABELS, toUnit } from "../assessment/labels";
import { niceStep } from "../history/ProgressChart";
import { fmt, fmtDay } from "./labels";

// One metric per chart (performance-analytics): a single series, so no legend; the
// title names it. Only stored points are drawn, joined in date order: no interpolated
// or extrapolated values. Estimates are dashed. The target is a labeled reference line.
// Color: the series teal already validated for the dark surface (ProgressChart).
const COLOR = "#1fa98e";
const W = 640;
const H = 200;
const PAD = { l: 52, r: 76, t: 14, b: 28 };

export function HistoryChart(props: {
  title: string;
  points: SeriesPoint[];
  unit: DisplayUnit;
  /** Display step in SI (load increment for e1RM). */
  step?: number;
  target?: number | null;
  compact?: boolean;
  /** Shows kg series in pounds when "lb" (reports follow the training settings). */
  weightUnit?: WeightUnit;
}) {
  const [hover, setHover] = useState<number | null>(null);
  const { points, unit } = props;
  const h = props.compact ? 64 : H;
  const pad = props.compact ? { l: 4, r: 4, t: 6, b: 6 } : PAD;
  if (points.length === 0)
    return props.compact ? null : <p className="muted small chart-empty">Sin datos en este periodo.</p>;
  const lb = unit === "kg" && props.weightUnit === "lb";
  const show = (si: number) => (lb ? si / KG_PER_LB : toUnit(si, unit));
  const unitLabel = lb ? "lb" : UNIT_LABELS[unit];
  const valueText = (si: number) => (lb ? `${formatNumber(Math.round(show(si) * 10) / 10)} lb` : fmt(si, unit, props.step));
  const vals = points.map((p) => show(p.value));
  const target = props.target === null || props.target === undefined ? null : show(props.target);
  const all = target === null ? vals : [...vals, target];
  const lo = Math.min(...all);
  const hi = Math.max(...all);
  const step = niceStep((hi - lo || Math.max(1, Math.abs(hi) * 0.1)) / 3);
  const y0 = Math.floor(lo / step) * step - (lo % step === 0 ? step : 0);
  const y1 = Math.ceil(hi / step) * step + (hi % step === 0 ? step : 0);
  const t0 = Date.parse(points[0]!.on);
  const t1 = Date.parse(points[points.length - 1]!.on);
  // Time scale: gaps between dates stay visible as distance, nothing is filled in.
  const x = (on: string) =>
    points.length === 1 ? (pad.l + W - pad.r) / 2 : pad.l + ((Date.parse(on) - t0) / (t1 - t0 || 1)) * (W - pad.l - pad.r);
  const y = (v: number) => pad.t + (1 - (v - y0) / (y1 - y0 || 1)) * (h - pad.t - pad.b);
  const ticks: number[] = [];
  for (let t = y0; t <= y1 + step / 2; t += step) ticks.push(Math.round(t * 100) / 100);
  const dashed = points.some((p) => p.estimated);
  const d = points.map((p, i) => `${i ? "L" : "M"}${x(p.on)},${y(vals[i]!)}`).join("");
  const hp = hover === null ? null : points[hover];

  if (props.compact)
    return (
      <svg className="sparkline" viewBox={`0 0 ${W} ${h}`} preserveAspectRatio="none" aria-hidden="true">
        {points.length > 1 && <path d={d} fill="none" stroke={COLOR} strokeWidth="5" strokeDasharray={dashed ? "14 10" : undefined} />}
        {points.length === 1 && <circle cx={x(points[0]!.on)} cy={y(vals[0]!)} r={8} fill={COLOR} />}
      </svg>
    );

  return (
    <figure className="chart">
      <figcaption>
        {props.title} ({unitLabel}){dashed ? " · línea discontinua: estimación" : ""}
      </figcaption>
      <div className="chart-wrap">
        <svg
          viewBox={`0 0 ${W} ${h}`}
          role="img"
          aria-label={`${props.title}: ${points.length} ${points.length === 1 ? "registro" : "registros"} entre ${fmtDay(points[0]!.on)} y ${fmtDay(points[points.length - 1]!.on)}`}
          onPointerLeave={() => setHover(null)}
        >
          {ticks.map((t) => (
            <g key={t}>
              <line x1={pad.l} x2={W - pad.r} y1={y(t)} y2={y(t)} stroke="var(--line)" strokeWidth="1" />
              <text x={pad.l - 6} y={y(t) + 4} textAnchor="end" className="chart-axis">
                {formatNumber(t)}
              </text>
            </g>
          ))}
          {[points[0]!.on, points[points.length - 1]!.on]
            .filter((v, i, a) => a.indexOf(v) === i)
            .map((on) => (
              <text key={on} x={x(on)} y={h - 8} textAnchor="middle" className="chart-axis">
                {fmtDay(on)}
              </text>
            ))}
          {target !== null && (
            <g data-testid="target-line">
              <line x1={pad.l} x2={W - pad.r} y1={y(target)} y2={y(target)} stroke="var(--text-dim)" strokeWidth="1.5" strokeDasharray="2 4" />
              <text x={W - pad.r + 6} y={y(target) + 4} className="chart-label">
                Objetivo
              </text>
            </g>
          )}
          {points.length > 1 && <path data-testid="series-line" d={d} fill="none" stroke={COLOR} strokeWidth="2" strokeDasharray={dashed ? "6 5" : undefined} />}
          {points.map((p, i) => (
            <g key={p.at}>
              <circle cx={x(p.on)} cy={y(vals[i]!)} r={4} fill={COLOR} stroke="var(--bg-elev)" strokeWidth="2" />
              {/* Hit target larger than the mark. */}
              <circle cx={x(p.on)} cy={y(vals[i]!)} r={14} fill="transparent" onPointerEnter={() => setHover(i)} onFocus={() => setHover(i)} />
            </g>
          ))}
          {hp && (
            <g className="chart-hover" pointerEvents="none">
              <line x1={x(hp.on)} x2={x(hp.on)} y1={pad.t} y2={h - pad.b} stroke="var(--line-strong)" />
              <text x={Math.min(x(hp.on) + 8, W - 150)} y={pad.t + 12} className="chart-label">
                {fmtDay(hp.on)} · {valueText(hp.value)}
              </text>
            </g>
          )}
        </svg>
      </div>
      {points.length === 1 && <p className="muted small">Un solo registro: sin tendencia.</p>}
      <details className="chart-table">
        <summary>Ver datos</summary>
        <table>
          <thead>
            <tr>
              <th>Fecha</th>
              <th>Valor</th>
            </tr>
          </thead>
          <tbody>
            {points.map((p) => (
              <tr key={p.at}>
                <td>{fmtDay(p.on)}</td>
                <td>
                  {valueText(p.value)}
                  {p.estimated ? " (estimación)" : ""}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
