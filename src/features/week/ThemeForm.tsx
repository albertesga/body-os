// Name, colour and weekly goal of a theme.
import { useRef, useState } from "react";
import type { AppError } from "../../ipc/bindings/AppError";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { ThemeColor } from "../../ipc/bindings/ThemeColor";
import type { ThemeInput } from "../../ipc/bindings/ThemeInput";
import { useFirstError } from "../../shared/useFirstError";
import { Field, invalidProps } from "./Field";
import { COLOR_IDS, colorVars, THEME_COLORS } from "./palette";

export function ThemeForm(props: {
  theme?: PlanTheme;
  /** Colour offered for a new theme. */
  suggested: ThemeColor;
  onSave: (t: ThemeInput) => Promise<AppError | undefined>;
  onArchive?: () => void;
  onClose: () => void;
}) {
  const t = props.theme;
  const [name, setName] = useState(t?.name ?? "");
  const [color, setColor] = useState<ThemeColor>(t?.color ?? props.suggested);
  const [goal, setGoal] = useState(t?.weekly_goal_min ? String(t.weekly_goal_min) : "");
  const [error, setError] = useState<AppError>();
  const panel = useRef<HTMLFormElement>(null);
  useFirstError(panel, error);
  return (
    <form
      ref={panel}
      className="wk-panel"
      aria-label={t ? `Tema ${t.name}` : "Nuevo tema"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        const minutes = goal.trim() === "" ? null : Number(goal);
        if (minutes !== null && !Number.isInteger(minutes)) return setError({ kind: "validation", field: "weekly_goal_min", message: "Escribe los minutos con un número entero." });
        void props.onSave({ id: t?.id ?? null, name, color, weekly_goal_min: minutes }).then(setError);
      }}
    >
      <header>
        <h2>{t ? "Tema" : "Nuevo tema"}</h2>
        <button type="button" className="btn btn-ghost" onClick={props.onClose}>
          Cerrar
        </button>
      </header>
      <Field label="Nombre" field="name" error={error}>
        <input autoFocus value={name} maxLength={24} onChange={(e) => setName(e.target.value)} {...invalidProps(error, "name")} />
      </Field>
      <fieldset className="wk-themes">
        <legend>Color</legend>
        {COLOR_IDS.map((c) => (
          <label key={c} style={colorVars(c)}>
            <input type="radio" name="color" checked={color === c} onChange={() => setColor(c)} />
            {THEME_COLORS[c].label}
          </label>
        ))}
      </fieldset>
      <Field label="Objetivo semanal en minutos (opcional)" field="weekly_goal_min" error={error}>
        <input type="number" min={15} max={6000} step={15} value={goal} onChange={(e) => setGoal(e.target.value)} {...invalidProps(error, "weekly_goal_min")} />
      </Field>
      <div className="wk-actions">
        {error && !["name", "weekly_goal_min"].includes(error.field ?? "") && (
          <p className="banner banner-error" role="alert">
            {error.message}
          </p>
        )}
        <button type="submit" className="btn btn-primary">
          Guardar
        </button>
        {props.onArchive && (
          <button type="button" className="btn btn-ghost" onClick={props.onArchive}>
            Archivar
          </button>
        )}
      </div>
    </form>
  );
}
