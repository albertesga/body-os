import { useState } from "react";

/** Whole number typed by hand. While it is empty or out of its limits nothing changes; on
 * leaving, a number out of limits goes to the nearest one and an empty field comes back. */
export function NumberField(props: {
  label: string;
  value: number | null;
  min: number;
  max: number;
  step?: number;
  /** Empty is a value too ("no target"). */
  optional?: boolean;
  placeholder?: string;
  invalid?: boolean;
  onChange: (value: number | null) => void;
}) {
  const [typed, setTyped] = useState<string>();
  return (
    <label>
      {props.label}
      <input
        type="number"
        min={props.min}
        max={props.max}
        step={props.step}
        placeholder={props.placeholder}
        aria-invalid={props.invalid || undefined}
        value={typed ?? props.value ?? ""}
        onChange={(e) => {
          const text = e.target.value;
          setTyped(text);
          const n = Number(text);
          if (text === "") {
            if (props.optional) props.onChange(null);
          } else if (Number.isInteger(n) && n >= props.min && n <= props.max) props.onChange(n);
        }}
        onBlur={() => {
          const n = Math.round(Number(typed));
          if (typed && !Number.isNaN(n)) props.onChange(Math.max(props.min, Math.min(props.max, n)));
          setTyped(undefined);
        }}
      />
    </label>
  );
}
