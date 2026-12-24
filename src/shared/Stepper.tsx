/** A value changed with − and +, without the keyboard. */
export function Stepper(props: { label: string; text: string; /** What the value belongs to, for screen readers. */ of: string; onStep: (direction: -1 | 1) => void; min?: boolean; max?: boolean }) {
  const what = `${props.label.toLowerCase()} en ${props.of}`;
  return (
    <div className="stepper" role="group" aria-label={`${props.label} en ${props.of}`}>
      <span className="stepper-label">{props.label}</span>
      <button type="button" aria-label={`Menos ${what}`} disabled={props.min} onClick={() => props.onStep(-1)}>
        −
      </button>
      <output>{props.text}</output>
      <button type="button" aria-label={`Más ${what}`} disabled={props.max} onClick={() => props.onStep(1)}>
        +
      </button>
    </div>
  );
}
