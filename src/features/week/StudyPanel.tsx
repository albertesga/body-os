// Everything about one planned study session, with an hour or still waiting for it. What is
// studied is composed by Aprender when it starts; here only the slot waits for the button.
import { useState } from "react";
import type { AppError } from "../../ipc/bindings/AppError";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { StudyStatus } from "../../ipc/bindings/StudyStatus";
import { durationText, hourText, parseHour } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { isWorkshop, WORKSHOP_MINUTES } from "../learn/labels";
import { useLearnState } from "../learn/useLearnState";
import { Field, invalidProps } from "./Field";
import type { Slot } from "./IslandPanel";
import { DAY_END, MIN_STUDY } from "./layout";

export const studyLengthError = (max: number) => `La sesión debe durar entre ${MIN_STUDY} y ${max} minutos.`;

export function StudyPanel(props: {
  block: StudyBlock;
  /** Hour offered to a session that has none. */
  offered?: number;
  /** Longest session, in minutes. */
  max: number;
  busy: boolean;
  /** Error of the last change asked for here. */
  error?: string;
  onSlot: (s: Slot) => void;
  onMove: (s: Slot) => void;
  onStudy?: () => void;
  onStatus: (to: StudyStatus) => void;
  onRemove: () => void;
  onClose: () => void;
}) {
  const { block, max } = props;
  const [date, setDate] = useState(block.date);
  const [hour, setHour] = useState(hourText(block.start_min ?? props.offered ?? 19 * 60));
  const [minutes, setMinutes] = useState(String(block.duration_min));
  const [error, setError] = useState<AppError>();
  const pending = block.status === "pending";
  const moved = block.start_min === null || date !== block.date || hour !== hourText(block.start_min) || minutes !== String(block.duration_min);
  // One copied from Learn OS can be longer than what the profile allows now: it may stay so.
  const longest = Math.max(max, block.duration_min);
  const fits = (n: number) => Number.isInteger(n) && n >= MIN_STUDY && n <= longest;

  const draw = (d: string, h: string, m: string) => {
    const [at, length] = [parseHour(h), Number(m)];
    if (d && at !== null && fits(length)) props.onSlot({ date: d, start_min: Math.min(at, DAY_END - length), duration_min: length });
  };
  return (
    <section className="wk-panel" aria-label="Estudio" data-module="learn">
      <header>
        <h2 tabIndex={-1}>{block.title}</h2>
        <button type="button" className="btn btn-ghost" onClick={props.onClose}>
          Cerrar
        </button>
      </header>
      {props.error && (
        <p className="banner banner-error" role="alert">
          {props.error}
        </p>
      )}
      {pending ? (
        <>
          {props.onStudy && (
            <button type="button" className="btn btn-primary wk-start" onClick={props.onStudy}>
              Estudiar
            </button>
          )}
          <form
            className="wk-panel"
            aria-label="Día y hora"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              const [start, length] = [parseHour(hour), Number(minutes)];
              const fail = (field: string, message: string) => setError({ kind: "validation", field, message });
              if (!date) return fail("date", "Elige un día.");
              if (start === null) return fail("start_min", "Escribe la hora.");
              if (!fits(length)) return fail("duration_min", studyLengthError(longest));
              setError(undefined);
              props.onMove({ date, start_min: start, duration_min: length });
            }}
          >
            <Field label="Día" field="date" error={error}>
              <input
                type="date"
                value={date}
                onChange={(e) => {
                  setDate(e.target.value);
                  draw(e.target.value, hour, minutes);
                }}
                {...invalidProps(error, "date")}
              />
            </Field>
            <div className="wk-two">
              <Field label="Empieza" field="start_min" error={error}>
                <input
                  type="time"
                  value={hour}
                  onChange={(e) => {
                    setHour(e.target.value);
                    draw(date, e.target.value, minutes);
                  }}
                  {...invalidProps(error, "start_min")}
                />
              </Field>
              <Field label="Minutos" field="duration_min" error={error}>
                <input
                  type="number"
                  min={MIN_STUDY}
                  max={longest}
                  step={5}
                  value={minutes}
                  onChange={(e) => {
                    setMinutes(e.target.value);
                    draw(date, hour, e.target.value);
                  }}
                  {...invalidProps(error, "duration_min")}
                />
              </Field>
            </div>
            {moved && (
              <button type="submit" className="btn btn-primary" disabled={props.busy}>
                {block.start_min === null ? "Dar hora" : "Guardar la hora"}
              </button>
            )}
          </form>
          <div className="row">
            <button type="button" className="btn-text" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onStatus("done")}>
              Marcar como hecha
            </button>
            <button type="button" className="btn-text" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onStatus("skipped")}>
              Hoy me la salto
            </button>
            <button type="button" className="btn-text" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onRemove()}>
              Quitar
            </button>
          </div>
        </>
      ) : (
        <>
          <p className="wk-hint">{block.status === "done" ? `Hecha: ${durationText(block.duration_min)} de estudio. Se queda en su hora.` : "Te la has saltado: no cuenta en la semana."}</p>
          <button type="button" className="btn" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onStatus("pending")}>
            Volver a dejarla pendiente
          </button>
        </>
      )}
    </section>
  );
}

/** What a new island of Aprender is for: just the time, or a session of one domain. */
export function StudyChoice(props: { value: string | null; onChange: (domain: { id: string; name: string } | null, minutes: number) => void }) {
  const { data } = useLearnState();
  if (data?.status !== "ready") return null;
  const mine = data.domains.filter((d) => data.settings?.domains.includes(d.id));
  return (
    <div className="wk-field">
      <label>
        Qué vas a estudiar
        <select value={props.value ?? ""} onChange={(e) => {
            const id = e.target.value;
            props.onChange(mine.find((d) => d.id === id) ?? null, isWorkshop(id) ? WORKSHOP_MINUTES : data.session_minutes);
          }}>
          <option value="">Lo decido luego</option>
          {mine.map((d) => (
            <option key={d.id} value={d.id}>
              {d.name}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}
