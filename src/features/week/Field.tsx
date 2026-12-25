import type { ReactNode } from "react";
import type { AppError } from "../../ipc/bindings/AppError";

/** Attributes that tie an input to the error of its field. */
export function invalidProps(error: AppError | undefined, field: string) {
  return error?.field === field ? { "aria-invalid": true, "aria-describedby": `wk-error-${field}` } : {};
}

/** Label, input and its error, which stays out of the name of the input. */
export function Field(props: { label: string; field: string; error?: AppError; children: ReactNode }) {
  return (
    <div className="wk-field">
      <label>
        {props.label}
        {props.children}
      </label>
      <FieldError field={props.field} error={props.error} />
    </div>
  );
}

export function FieldError(props: { field: string; error?: AppError }) {
  if (props.error?.field !== props.field) return null;
  return (
    <p className="field-error" id={`wk-error-${props.field}`} role="alert">
      {props.error.message}
    </p>
  );
}
