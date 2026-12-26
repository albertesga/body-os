// What is done in a pause: first the answer from memory, then what the user has of that part.
import { useState } from "react";
import type { PauseAction } from "../../../ipc/bindings/learn/PauseAction";
import type { PauseActivityType } from "../../../ipc/bindings/learn/PauseActivityType";
import type { PauseReveal } from "../../../ipc/bindings/learn/PauseReveal";
import type { RecallLevel } from "../../../ipc/bindings/learn/RecallLevel";
import type { VideoActivityResult } from "../../../ipc/bindings/learn/VideoActivityResult";
import { tools } from "../../../ipc/learnTools";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { clock } from "../toolLabels";

const RECALL: { id: RecallLevel; label: string }[] = [
  { id: "main", label: "Lo principal" },
  { id: "partial", label: "Una parte" },
  { id: "none", label: "Casi nada" },
];

export function PauseActivity(props: {
  sessionId: number;
  type: PauseActivityType;
  from: number | null;
  at: number;
  /** It answers to a pause that was due, which can wait or be left. */
  prompt: boolean;
  onSaved: () => void;
  onLater: (action: PauseAction) => void;
  onDone: () => void;
}) {
  const { type } = props;
  const [values, setValues] = useState<Record<string, string>>({});
  const [result, setResult] = useState<VideoActivityResult>();
  const { busy, error, act } = useAct();
  if (result) return <After type={type} result={result} prompt={props.prompt} onDone={props.onDone} />;
  const response = Object.fromEntries(type.fields.map((f) => [f.key, f.kind === "items" ? (values[f.key] ?? "").split("\n").filter((x) => x.trim()) : (values[f.key] ?? "")]));
  return (
    <form
      className="mini-form"
      aria-label={type.label}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(
          () => tools.recordVideoActivity({ sessionId: props.sessionId, typeKey: type.key, seconds: props.at, windowStart: props.from, response, fromPrompt: props.prompt }),
          (r) => {
            setResult(r);
            props.onSaved();
          },
        );
      }}
    >
      <h2>{type.label}</h2>
      {props.from !== null && (
        <p className="muted">
          De {clock(props.from)} a {clock(props.at)}
        </p>
      )}
      <p>{type.instructions}</p>
      {type.fields.map((f) => (
        <label key={f.key}>
          {f.label}
          {f.kind === "text" ? (
            <input value={values[f.key] ?? ""} onChange={(e) => setValues({ ...values, [f.key]: e.target.value })} />
          ) : (
            <textarea rows={4} value={values[f.key] ?? ""} placeholder={f.kind === "items" ? "Uno en cada línea" : undefined} onChange={(e) => setValues({ ...values, [f.key]: e.target.value })} />
          )}
        </label>
      ))}
      <Problem text={error} />
      <button type="submit" className="btn-go" disabled={busy}>
        {type.retrievalFirst ? "Guardar y ver mis notas" : "Guardar"}
      </button>
      <div className="row">
        {props.prompt ? (
          <>
            <button type="button" className="btn" onClick={() => props.onLater("snooze")}>
              Un minuto más
            </button>
            <button type="button" className="btn-text" onClick={() => props.onLater("skip")}>
              Saltar esta pausa
            </button>
          </>
        ) : (
          <button type="button" className="btn-text" onClick={props.onDone}>
            Cancelar
          </button>
        )}
      </div>
    </form>
  );
}

function After({ type, result, prompt, onDone }: { type: PauseActivityType; result: VideoActivityResult; prompt: boolean; onDone: () => void }) {
  const [recall, setRecall] = useState<RecallLevel | null>(null);
  const [criteria, setCriteria] = useState<string[]>([]);
  const { busy, error, act } = useAct();
  const judged = type.retrievalFirst || type.criteria.length > 0;
  const go = () => {
    if (!judged || (recall === null && criteria.length === 0)) return onDone();
    void act(() => tools.saveVideoCheck(result.activity.id, { criteria, recall }), onDone);
  };
  return (
    <section className="mini-form" aria-label="Tu respuesta está guardada">
      <h2>Compáralo</h2>
      {result.reveal && <Reveal reveal={result.reveal} />}
      {type.retrievalFirst && (
        <div>
          <p>¿Cuánto recordabas?</p>
          <Picks label="Cuánto recordabas" value={recall} onChange={setRecall} options={RECALL} />
        </div>
      )}
      {type.criteria.length > 0 && (
        <fieldset className="q">
          <legend>{type.rubricLabel ?? "Míralo con calma"}</legend>
          {type.criteria.map((c) => (
            <label key={c.key} className="wk-check">
              <input type="checkbox" checked={criteria.includes(c.key)} onChange={(e) => setCriteria(e.target.checked ? [...criteria, c.key] : criteria.filter((k) => k !== c.key))} />
              {c.label}
            </label>
          ))}
        </fieldset>
      )}
      {type.key === "predict" && <p className="muted">Más adelante podrás decir si ha pasado.</p>}
      <Problem text={error} />
      <button type="button" className="btn-go" disabled={busy} onClick={go}>
        {prompt ? "Seguir viendo" : "Listo"}
      </button>
    </section>
  );
}

function Reveal({ reveal: r }: { reveal: PauseReveal }) {
  const none = r.notes.length + r.marks.length + r.segments.length === 0;
  return (
    <div>
      <p className="muted">
        Lo que tienes de {clock(r.windowStart)} a {clock(r.windowEnd)}
      </p>
      {none && <p>No tomaste notas en esta parte{r.noTranscript ? " y no hay transcripción" : ""}.</p>}
      <ul className="plain-list">
        {r.notes.map((n) => (
          <li key={`n${n.id}`}>
            <span>{n.body}</span>
            <span className="muted">{n.display}</span>
          </li>
        ))}
        {r.marks.map((m) => (
          <li key={`m${m.seconds}-${m.label}`}>
            <span>{[m.label, m.notes].filter(Boolean).join(": ")}</span>
            <span className="muted">{m.display}</span>
          </li>
        ))}
        {r.segments.map((g, i) => (
          <li key={`s${i}`}>
            <span>
              {g.speaker && `${g.speaker}: `}
              {g.text}
            </span>
            <span className="muted">{g.display}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
