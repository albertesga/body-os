import { useState, type InputHTMLAttributes } from "react";

export const parseAmount = (s: string): number | null => {
  const text = s.trim().replace(",", ".");
  const n = Number(text);
  return text === "" || !Number.isFinite(n) || n < 0 ? null : n;
};
const shown = (n: number | null) => (n === null ? "" : String(Math.round(n * 100) / 100).replace(".", ","));

/** An amount with decimals, with a comma or a point. An empty field is `null`; what is not a
 * number changes nothing until it is. */
export function AmountField(props: {
  label: string;
  /** The label is only read aloud: what the amount is of is next to it. */
  quiet?: boolean;
  value: number | null;
  unit?: string;
  hint?: string;
  required?: boolean;
  onChange: (n: number | null) => void;
  input?: InputHTMLAttributes<HTMLInputElement>;
}) {
  const [typed, setTyped] = useState<string>();
  const wrong = typed !== undefined && typed.trim() !== "" && parseAmount(typed) === null;
  const field = (
    <span className="amount-field">
      <input
        type="text"
        inputMode="decimal"
        autoComplete="off"
        aria-label={props.quiet ? props.label : undefined}
        aria-invalid={wrong || undefined}
        required={props.required}
        value={typed ?? shown(props.value)}
        onChange={(e) => {
          setTyped(e.target.value);
          const n = parseAmount(e.target.value);
          if (n !== null || e.target.value.trim() === "") props.onChange(n);
        }}
        onBlur={() => setTyped(undefined)}
        {...props.input}
      />
      {props.unit && <span>{props.unit}</span>}
    </span>
  );
  if (props.quiet) return field;
  return (
    <label>
      {props.label}
      {field}
      {props.hint && <small>{props.hint}</small>}
    </label>
  );
}
