// One field of a kind of card, according to what it holds.
import { useId } from "react";
import type { FieldDef } from "../../ipc/bindings/learn/FieldDef";
import type { JsonValue } from "../../ipc/bindings/serde_json/JsonValue";
import { isHistoricalDate, type HistoricalDate } from "./dates";

export const CHOICES: Record<string, string> = { very_formal: "Muy formal", formal: "Formal", neutral: "Neutro", informal: "Informal", colloquial: "Coloquial", vulgar: "Vulgar" };

/** What a field says, to read it. */
export const lines = (v: unknown): string => (Array.isArray(v) ? v.join("\n") : typeof v === "string" ? v : typeof v === "number" ? String(v) : "");

export function TypeField(props: { def: FieldDef; value: JsonValue | undefined; onChange: (value: JsonValue) => void }) {
  const { def, value, onChange } = props;
  if (def.kind === "historical_date") return <DateField {...props} />;
  const text = lines(value);
  const field = () => {
    switch (def.kind) {
      case "long_text":
        return <textarea rows={3} value={text} onChange={(e) => onChange(e.target.value)} />;
      case "list":
        return <textarea rows={3} value={text} placeholder="Uno en cada línea" onChange={(e) => onChange(e.target.value.split("\n"))} />;
      case "rating":
      case "choice": {
        const options = def.kind === "rating" ? ["1", "2", "3", "4", "5"] : (def.options ?? []);
        return (
          <select value={text} onChange={(e) => onChange(def.kind === "rating" ? (e.target.value ? Number(e.target.value) : null) : e.target.value)}>
            <option value="">Sin indicar</option>
            {options.map((o) => (
              <option key={o} value={o}>
                {CHOICES[o] ?? o}
              </option>
            ))}
          </select>
        );
      }
      default:
        return <input type={def.kind === "url" ? "url" : "text"} value={text} onChange={(e) => onChange(e.target.value)} />;
    }
  };
  return (
    <label>
      {def.label}
      {field()}
    </label>
  );
}

/** Year and era, with an optional end. The rest of the date, if it has it, stays as it is. */
function DateField({ def, value, onChange }: { def: FieldDef; value: JsonValue | undefined; onChange: (value: JsonValue) => void }) {
  const id = useId();
  const date: HistoricalDate | undefined = isHistoricalDate(value) ? value : undefined;
  const save = (d: HistoricalDate | null) => onChange(d as unknown as JsonValue);
  const signed = (text: string, before: boolean) => {
    const n = Math.trunc(Math.abs(Number(text)));
    return text.trim() && n > 0 ? (before ? -n : n) : undefined;
  };
  const edit = (which: "start" | "end", text: string, before: boolean) => {
    const year = signed(text, before);
    const base: HistoricalDate = date ?? { start: { year: 1 }, precision: "year", certainty: "certain" };
    if (which === "start") return save(year === undefined ? null : { ...base, start: { ...base.start, year }, display: undefined });
    save({ ...base, end: year === undefined ? undefined : { ...base.end, year }, display: undefined });
  };
  const point = (which: "start" | "end", label: string) => {
    const y = date?.[which]?.year;
    const before = (y ?? 1) < 0;
    return (
      <div>
        <label htmlFor={`${id}-${which}`}>{label}</label>
        <div className="row">
          <input id={`${id}-${which}`} inputMode="numeric" disabled={which === "end" && !date} value={y === undefined ? "" : Math.abs(y)} onChange={(e) => edit(which, e.target.value, before)} />
          <label className="wk-check">
            <input type="checkbox" checked={before} disabled={y === undefined} onChange={(e) => edit(which, String(Math.abs(y ?? 1)), e.target.checked)} />
            a. C.
          </label>
        </div>
      </div>
    );
  };
  return (
    <fieldset className="q">
      <legend>{def.label}</legend>
      <div className="pair">
        {point("start", "Año")}
        {point("end", "Hasta (opcional)")}
      </div>
      <label className="wk-check">
        <input type="checkbox" disabled={!date} checked={date?.certainty === "approximate"} onChange={(e) => date && save({ ...date, certainty: e.target.checked ? "approximate" : "certain", display: undefined })} />
        Es aproximada
      </label>
    </fieldset>
  );
}
