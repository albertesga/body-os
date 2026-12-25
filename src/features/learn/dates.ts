// Historical dates of the cards, as the engine stores them: signed years without year 0.

export interface HistoricalDate {
  start: { year: number; month?: number; day?: number };
  end?: { year: number; month?: number; day?: number };
  precision: "day" | "month" | "year" | "decade" | "century";
  certainty: "certain" | "approximate" | "uncertain" | "disputed";
  display?: string;
  notes?: string;
}

const yearText = (y: number) => (y < 0 ? `${-y} a. C.` : String(y));

/** Same text as the engine. */
export function historicalText(d: HistoricalDate): string {
  if (d.display?.trim()) return d.display.trim();
  const point = (p: HistoricalDate["start"]) => {
    if (d.precision === "day" && p.month && p.day) return `${p.day}/${p.month}/${yearText(p.year)}`;
    if ((d.precision === "day" || d.precision === "month") && p.month) return `${p.month}/${yearText(p.year)}`;
    if (d.precision === "decade") return `década de ${yearText(p.year)}`;
    if (d.precision === "century") return `siglo de ${yearText(p.year)}`;
    return yearText(p.year);
  };
  const s = d.end ? `${point(d.start)}–${point(d.end)}` : point(d.start);
  if (d.certainty === "approximate") return `c. ${s}`;
  if (d.certainty === "uncertain") return `${s} (incierta)`;
  if (d.certainty === "disputed") return `${s} (disputada)`;
  return s;
}

export const isHistoricalDate = (v: unknown): v is HistoricalDate => typeof v === "object" && v !== null && typeof (v as HistoricalDate).start?.year === "number";
