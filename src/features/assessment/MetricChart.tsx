import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { Measurement } from "../../ipc/bindings/Measurement";
import { niceStep } from "../history/ProgressChart";
import { formatNumber } from "../../shared/units";
import { SIDE_LABELS, SOURCE_LABELS, UNIT_LABELS, formatDay, toUnit } from "./labels";

// Same palette as the progress chart (validated with the dataviz validator on the dark
// surface). Estimates are dashed; corrected results are left out.
const COLORS = ["#1fa98e", "#d0802a"];
const W = 640;
const H = 220;
const PAD = { l: 48, r: 110, t: 16, b: 28 };

type Series = { key: string; name: string; dashed: boolean; pts: { on: string; v: number }[] };

export function MetricChart(props: { measurements: Measurement[]; unit: DisplayUnit }) {
  const valid = [...props.measurements].filter((m) => m.superseded_by === null).reverse();
  const map = new Map<string, Series>();
  for (const m of valid)
    for (const s of m.sides) {
      if (s.value === null) continue;
      const key = `${s.side}-${s.measurement_source}`;
      const name = [SIDE_LABELS[s.side], SOURCE_LABELS[s.measurement_source], s.value_kind === "estimated" ? "estimación" : "medido"]
        .filter(Boolean)
        .join(" · ");
      const ser = map.get(key) ?? { key, name, dashed: s.value_kind === "estimated", pts: [] };
      ser.pts.push({ on: m.performed_on, v: toUnit(s.value, props.unit) });
      map.set(key, ser);
    }
  // Two validated colors: further series are named below the chart, never dropped silently.
  const allSeries = [...map.values()];
  const series = allSeries.slice(0, 2);
  const hidden = allSeries.slice(2);
  const days = [...new Set(series.flatMap((s) => s.pts.map((p) => p.on)))].sort();
  const all = series.flatMap((s) => s.pts.map((p) => p.v));
  if (days.length < 2 || all.length === 0) return null;
  const lo = Math.min(...all);
  const hi = Math.max(...all);
  const step = niceStep((hi - lo || Math.max(1, hi * 0.1)) / 3);
  const y0 = Math.floor(lo / step) * step;
  const y1 = Math.ceil(hi / step) * step + (hi % step === 0 ? step : 0);
  const x = (on: string) => PAD.l + (days.indexOf(on) * (W - PAD.l - PAD.r)) / (days.length - 1);
  const y = (v: number) => PAD.t + (1 - (v - y0) / (y1 - y0 || 1)) * (H - PAD.t - PAD.b);
  const ticks: number[] = [];
  for (let t = y0; t <= y1 + step / 2; t += step) ticks.push(Math.round(t * 100) / 100);
  return (
    <figure className="chart">
      <figcaption>Evolución ({UNIT_LABELS[props.unit]})</figcaption>
      <div className="chart-wrap">
        <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`Evolución con ${days.length} fechas; los datos están en el historial`}>
          {ticks.map((t) => (
            <g key={t}>
              <line x1={PAD.l} x2={W - PAD.r} y1={y(t)} y2={y(t)} stroke="var(--line)" strokeWidth="1" />
              <text x={PAD.l - 6} y={y(t) + 4} textAnchor="end" className="chart-axis">{formatNumber(t)}</text>
            </g>
          ))}
          {[days[0]!, days[days.length - 1]!].map((d, i) => (
            <text key={d + i} x={x(d)} y={H - 8} textAnchor="middle" className="chart-axis">{formatDay(d)}</text>
          ))}
          {series.map((s, i) => {
            const color = COLORS[i] ?? COLORS[0]!;
            const d = s.pts.map((p, j) => `${j ? "L" : "M"}${x(p.on)},${y(p.v)}`).join("");
            const last = s.pts[s.pts.length - 1]!;
            return (
              <g key={s.key}>
                <path d={d} fill="none" stroke={color} strokeWidth="2" strokeDasharray={s.dashed ? "6 5" : undefined} />
                {s.pts.map((p) => <circle key={p.on} cx={x(p.on)} cy={y(p.v)} r={4} fill={color} stroke="var(--bg-elev)" strokeWidth="2" />)}
                <text x={x(last.on) + 8} y={y(last.v) + 4} className="chart-label">{s.name}</text>
              </g>
            );
          })}
        </svg>
      </div>
      {hidden.length > 0 && (
        <p className="muted small">
          No dibujadas (consulta el historial): {hidden.map((h) => h.name || "serie").join(", ")}.
        </p>
      )}
    </figure>
  );
}
