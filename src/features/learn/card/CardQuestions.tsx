// The questions a card is reviewed with: the ones of the app and the user's own.
import { useCallback, useState } from "react";
import type { KnowledgeState } from "../../../ipc/bindings/learn/KnowledgeState";
import type { PromptInput } from "../../../ipc/bindings/learn/PromptInput";
import type { QuestionType } from "../../../ipc/bindings/learn/QuestionType";
import type { RetrievalPrompt } from "../../../ipc/bindings/learn/RetrievalPrompt";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { ASKS } from "./labels";

/** The ways of asking that can be written by hand. */
const KINDS: { id: QuestionType; label: string; state: KnowledgeState }[] = [
  { id: "short_answer", label: "Se responde de memoria", state: "meaning_recall" },
  { id: "multiple_choice", label: "Se elige entre varias", state: "recognition" },
];

export function CardQuestions({ cardId }: { cardId: number }) {
  const load = useLoad(useCallback(() => tools.listCardQuestions(cardId), [cardId]));
  const [saved, setSaved] = useState<RetrievalPrompt[]>();
  const [editing, setEditing] = useState<RetrievalPrompt | "new" | null>(null);
  const { busy, error, act } = useAct();
  const all = (saved ?? load.data)?.filter((p) => !p.archivedAt);
  const show = (list: RetrievalPrompt[]) => {
    setSaved(list);
    setEditing(null);
  };
  if (!all) return <Problem text={load.error} />;
  if (editing) return <QuestionForm key={editing === "new" ? 0 : editing.id} cardId={cardId} question={editing === "new" ? null : editing} onSaved={show} onCancel={() => setEditing(null)} />;
  return (
    <Fold summary={`Con qué se pregunta (${all.length})`} openWhen={saved}>
      <Problem text={error} />
      <ul className="rows">
        {all.map((p) => (
          <li key={p.id} className="row-line">
            <span>
              <b>{p.prompt}</b> {p.answer}
              <br />
              {[ASKS[p.knowledgeState], p.origin === "user" && "tuya", p.needsReview && "la tarjeta ha cambiado: mira si aún vale"].filter(Boolean).join(", ")}
            </span>
            <div className="row">
              <button type="button" className="btn" disabled={busy} aria-label={`Cambiar la pregunta «${p.prompt}»`} onClick={() => setEditing(p)}>
                Cambiar
              </button>
              <button type="button" className="btn-text" disabled={busy} aria-label={`Dejar de preguntar «${p.prompt}»`} onClick={() => void act(() => tools.archiveCardQuestion(cardId, p.id), show)}>
                Quitar
              </button>
            </div>
          </li>
        ))}
      </ul>
      <div className="row">
        <button type="button" className="btn" onClick={() => setEditing("new")}>
          Añadir una pregunta
        </button>
        <button type="button" className="btn-text" disabled={busy} onClick={() => void act(() => tools.regenerateCardQuestions(cardId), show)}>
          Rehacer las de la app
        </button>
      </div>
    </Fold>
  );
}

function QuestionForm(props: { cardId: number; question: RetrievalPrompt | null; onSaved: (list: RetrievalPrompt[]) => void; onCancel: () => void }) {
  const { cardId, question: q } = props;
  const [kind, setKind] = useState<QuestionType>(q?.questionType ?? "short_answer");
  const [prompt, setPrompt] = useState(q?.prompt ?? "");
  const [answer, setAnswer] = useState(q?.answer ?? "");
  const [options, setOptions] = useState((q?.options ?? []).filter((o) => o !== q?.answer).join("\n"));
  const { busy, error, act } = useAct();
  const choice = kind === "multiple_choice";
  const input: PromptInput = {
    // What it checks only changes with the way of asking.
    knowledgeState: q && q.questionType === kind ? q.knowledgeState : (KINDS.find((k) => k.id === kind)?.state ?? "meaning_recall"),
    questionType: kind,
    prompt,
    answer,
    options: choice ? [answer, ...options.split("\n")].map((o) => o.trim()).filter(Boolean) : [],
    scheduler: q && q.questionType === kind ? q.scheduler : null,
  };
  return (
    <form
      className="mini-form"
      aria-label="Pregunta de la tarjeta"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.saveCardQuestion(cardId, q?.id ?? null, input), props.onSaved);
      }}
    >
      <h2>{q ? "Cambiar la pregunta" : "Una pregunta tuya"}</h2>
      {(!q || KINDS.some((k) => k.id === q.questionType)) && (
        <label>
          Cómo se responde
          <select value={kind} onChange={(e) => setKind(e.target.value as QuestionType)}>
            {KINDS.map((k) => (
              <option key={k.id} value={k.id}>
                {k.label}
              </option>
            ))}
          </select>
        </label>
      )}
      <label>
        Pregunta
        <textarea rows={2} autoFocus value={prompt} onChange={(e) => setPrompt(e.target.value)} />
      </label>
      <label>
        Respuesta
        <textarea rows={2} value={answer} onChange={(e) => setAnswer(e.target.value)} />
      </label>
      {choice && (
        <label>
          Las que no son, una en cada línea
          <textarea rows={3} value={options} onChange={(e) => setOptions(e.target.value)} />
        </label>
      )}
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar la pregunta
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
