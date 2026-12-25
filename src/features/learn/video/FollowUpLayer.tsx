// Days after a video: its questions from memory and only then the notes. No card changes.
import { useCallback, useState } from "react";
import type { FollowUpResult } from "../../../ipc/bindings/learn/FollowUpResult";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { Big } from "../session/Frame";
import { NoteList } from "./VideoClose";

export function FollowUpLayer(props: { id: number; onClose: () => void; onOpenCard: (id: number) => void }) {
  const { id } = props;
  const load = useLoad(useCallback(() => tools.getVideoFollowUp(id), [id]));
  const [answers, setAnswers] = useState<Record<number, string>>({});
  const [result, setResult] = useState<FollowUpResult>();
  const { busy, error, act } = useAct();
  const f = load.data;
  const title = f?.followUp.sourceTitle ?? "Vídeo";
  return (
    <Layer label={title} onClose={props.onClose}>
      {!f ? (
        load.error ? (
          <div className="layer-form">
            <Problem text={load.error} />
          </div>
        ) : (
          <p className="loading">Cargando…</p>
        )
      ) : (
        <div className="split" data-domain="study">
          <div className="stage word-stage">
            <Big>{title}</Big>
          </div>
          {result ? (
            <div className="split-info">
              <h1>Tus notas</h1>
              {result.notes.length > 0 ? <NoteList notes={result.notes} /> : <p>De este vídeo no tomaste notas.</p>}
              {result.cards.length > 0 && (
                <section aria-label="Sus tarjetas">
                  <h2>Sus tarjetas</h2>
                  <ul className="rows">
                    {result.cards.map((c) => (
                      <li key={c.itemId}>
                        <button type="button" onClick={() => props.onOpenCard(c.itemId)}>
                          <b>{c.title}</b>
                        </button>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
              <button type="button" className="btn-go" onClick={props.onClose}>
                Listo
              </button>
            </div>
          ) : (
            <form
              className="split-info mini-form"
              noValidate
              onSubmit={(e) => {
                e.preventDefault();
                void act(() => tools.completeVideoFollowUp(id, f.questions.map((q) => ({ noteId: q.id, answer: answers[q.id] ?? "" }))), setResult);
              }}
            >
              <h1>¿Qué recuerdas?</h1>
              <p className="lead">De memoria. Después verás tus notas.</p>
              {f.questions.map((q) => (
                <label key={q.id}>
                  {q.body}
                  <textarea rows={3} value={answers[q.id] ?? ""} onChange={(e) => setAnswers({ ...answers, [q.id]: e.target.value })} />
                </label>
              ))}
              {f.questions.length === 0 && (
                <p>{f.concepts.length > 0 ? `Explica en voz alta: ${f.concepts.join(", ")}.` : "Cuenta en voz alta de qué iba y qué te pareció más importante."}</p>
              )}
              <Problem text={error} />
              <button type="submit" className="btn-go" disabled={busy}>
                Ver mis notas
              </button>
            </form>
          )}
        </div>
      )}
    </Layer>
  );
}
