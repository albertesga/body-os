import { useState } from "react";

const SIZES = [5, 12, 20];
/** Longest guided session, in minutes. */
export const LONGEST = 60;

/** How long the session lasts. One planned with another length keeps it as one more option. */
export function Sizes(props: { value: number; onChange: (minutes: number) => void }) {
  const [first] = useState(props.value);
  const sizes = SIZES.includes(first) ? SIZES : [...SIZES, first].sort((a, b) => a - b);
  return (
    <div className="sizes" role="group" aria-label="Duración">
      {sizes.map((m) => (
        <button key={m} type="button" aria-pressed={m === props.value} onClick={() => props.onChange(m)}>
          {m} min
        </button>
      ))}
    </div>
  );
}
