/** A big number changed with − and + or typed by hand. */
export function Dial(props: {
  id: string;
  label: string;
  value: string;
  placeholder?: string;
  decimal?: boolean;
  /** What each button does, for screen readers ("Quitar 2,5 kg"). */
  less: string;
  more: string;
  onType: (text: string) => void;
  onStep: (direction: -1 | 1) => void;
}) {
  return (
    <div className="dial">
      <label htmlFor={props.id}>{props.label}</label>
      <input id={props.id} inputMode={props.decimal ? "decimal" : "numeric"} value={props.value} placeholder={props.placeholder} onChange={(e) => props.onType(e.target.value)} />
      <div className="dial-steps">
        <button type="button" aria-label={props.less} onClick={() => props.onStep(-1)}>
          −
        </button>
        <button type="button" aria-label={props.more} onClick={() => props.onStep(1)}>
          +
        </button>
      </div>
    </div>
  );
}
