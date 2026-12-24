// Where the user answers, by kind of exercise.
import type { AttemptAnswer } from "../../../ipc/bindings/learn/AttemptAnswer";
import type { Exercise } from "../../../ipc/bindings/learn/Exercise";
import type { ExerciseFeedback } from "../../../ipc/bindings/learn/ExerciseFeedback";
import { move } from "../session/copy";
import { OptionButton, type OptionState } from "../session/Frame";
import { Timer } from "../session/Timer";
import { DATE_FLAG } from "./ExerciseParts";

interface Props {
  exercise: Exercise;
  answer: AttemptAnswer;
  locked: boolean;
  feedback?: ExerciseFeedback;
  onChange: (patch: Partial<AttemptAnswer>) => void;
}

const asText = (v: unknown) => (Array.isArray(v) ? v.join("\n") : typeof v === "string" ? v : "");

/** Something written that would be lost. */
export function answered(x: Exercise, a: AttemptAnswer): boolean {
  if (x.interaction === "ordering" || x.interaction === "choice") return false;
  return [a.text, a.notes, ...a.responses, ...Object.values(a.fields).map(asText)].some((t) => t.trim() !== "");
}

const noop = () => {};

export function AnswerFields(props: Props) {
  const { exercise: x, answer: a, locked, onChange } = props;
  if (locked && x.interaction !== "choice" && x.interaction !== "ordering") return <Written exercise={x} answer={a} />;
  switch (x.interaction) {
    case "recall":
    case "cloze":
      return (
        <textarea
          className="ans"
          aria-label="Tu respuesta (opcional)"
          rows={2}
          maxLength={4000}
          value={a.text}
          onChange={(e) => onChange({ text: e.target.value })}
          placeholder="Dilo en voz alta o escríbelo antes de mirar"
        />
      );
    case "choice":
      return <Choice {...props} />;
    case "ordering":
      return <Order {...props} />;
    case "structured":
    case "log":
      return (
        <div className="mini-form">
          {x.fields.map((f, i) => (
            <label key={f.key}>
              {f.label}
              {f.kind === "text" ? (
                <input autoFocus={i === 0} value={asText(a.fields[f.key])} onChange={(e) => onChange({ fields: { ...a.fields, [f.key]: e.target.value } })} />
              ) : (
                <textarea
                  rows={2}
                  value={asText(a.fields[f.key])}
                  placeholder={f.kind === "list" ? "Una en cada línea" : undefined}
                  onChange={(e) => onChange({ fields: { ...a.fields, [f.key]: f.kind === "list" ? e.target.value.split("\n") : e.target.value } })}
                />
              )}
            </label>
          ))}
        </div>
      );
    case "multi_response":
      return (
        <div className="mini-form">
          {a.responses.map((r, i) => (
            <label key={i}>
              {x.responseLabel ?? "Respuesta"} {i + 1}
              <input value={r} onChange={(e) => onChange({ responses: a.responses.map((y, j) => (j === i ? e.target.value : y)) })} />
            </label>
          ))}
          <button type="button" className="btn" onClick={() => onChange({ responses: [...a.responses, ""] })}>
            Añadir otra
          </button>
        </div>
      );
    case "oral":
      return (
        <>
          <Timer seconds={x.seconds ?? 60} onEnd={noop} />
          <div className="mini-form">
            <label>
              Qué has dicho y qué te ha costado
              <textarea rows={3} value={a.notes} onChange={(e) => onChange({ notes: e.target.value })} />
            </label>
          </div>
          <p className="muted">No se graba nada: habla en voz alta y apunta después.</p>
        </>
      );
  }
}

/** What the user answered, once it can't be changed: only what is not blank. */
function Written({ exercise: x, answer: a }: { exercise: Exercise; answer: AttemptAnswer }) {
  const rows = [
    ["Tu respuesta", a.text],
    ["Lo que has apuntado", a.notes],
    ...x.fields.map((f) => [f.label, asText(a.fields[f.key])]),
    ...a.responses.map((r, i) => [`${x.responseLabel ?? "Respuesta"} ${i + 1}`, r]),
  ].filter(([, text]) => text!.trim());
  if (rows.length === 0) return null;
  return (
    <dl className="card-details">
      {rows.map(([label, text]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{text}</dd>
        </div>
      ))}
    </dl>
  );
}

function Choice({ exercise: x, answer: a, locked, feedback, onChange }: Props) {
  const stateOf = (o: string): OptionState => {
    if (feedback?.correctOption) return o === feedback.correctOption ? "right" : o === a.choice ? "wrong" : "idle";
    return o === a.choice ? "selected" : "idle";
  };
  return (
    <div className="opts" role="group" aria-label="Elige una">
      {x.options.map((o) => (
        <OptionButton key={o} state={stateOf(o)} disabled={locked} onClick={() => onChange({ choice: o })}>
          {o}
        </OptionButton>
      ))}
    </div>
  );
}

function Order({ exercise: x, answer: a, locked, feedback, onChange }: Props) {
  if (feedback && feedback.correctOrder.length > 0)
    return (
      <ol className="ses-line" aria-label="Orden correcto">
        {feedback.correctOrder.map((e) => (
          <li key={e.id}>
            <span>
              {e.title}
              <small> {e.date}</small>
            </span>
          </li>
        ))}
      </ol>
    );
  return (
    <ol className="ses-line">
      {a.order.map((id, i) => {
        const card = x.items.find((c) => c.id === id);
        const title = card?.title ?? "";
        return (
          <li key={id}>
            <span>
              {title}
              {card?.dateFlag && <small> {DATE_FLAG[card.dateFlag]}</small>}
            </span>
            {!locked && (
              <>
                <button type="button" aria-label={`Subir ${title}`} disabled={i === 0} onClick={() => onChange({ order: move(a.order, i, -1) })}>
                  ↑
                </button>
                <button type="button" aria-label={`Bajar ${title}`} disabled={i === a.order.length - 1} onClick={() => onChange({ order: move(a.order, i, 1) })}>
                  ↓
                </button>
              </>
            )}
          </li>
        );
      })}
    </ol>
  );
}
