// Progress drawn as plates on a barbell: one plate per unit (a session of the week, a phase
// of a goal), solid when done. The text next to it always says the same with words.
import type { Zone } from "./zones";

export type Plate = { zone: Zone; done: boolean };

export function LoadedBar(props: { plates: Plate[]; label: string; sized?: boolean }) {
  const n = props.plates.length;
  return (
    <div className="loaded-bar" role="img" aria-label={props.label} data-dense={n > 6 || undefined}>
      <span className="collar" />
      {props.plates.map((p, i) => (
        <span
          key={i}
          className="plate"
          data-zone={p.zone}
          data-done={p.done || undefined}
          style={props.sized ? { height: `${100 - Math.min(i, 5) * 9}%` } : undefined}
        />
      ))}
    </div>
  );
}
