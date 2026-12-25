// What is left of a video once it is over: its ideas, the cards that can come from it, what was
// left to check and when to remember it again.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { VideoConsolidation } from "../../../ipc/bindings/learn/VideoConsolidation";
import type { VideoNote } from "../../../ipc/bindings/learn/VideoNote";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { countOf, longDate, whenLabel } from "../labels";
import { Big } from "../session/Frame";
import { ProposalList } from "../sources/ProposalList";
import { NOTE } from "../toolLabels";

const AGAIN = [1, 3, 7];

export function VideoClose(props: { sessionId: number; state: LearnState; onDone: () => void; onOpenCard: (id: number) => void }) {
  const { sessionId } = props;
  const load = useLoad(useCallback(() => tools.getVideoClose(sessionId), [sessionId]));
  const [saved, setSaved] = useState<VideoConsolidation>();
  const c = saved ?? load.data;
  if (!c)
    return load.error ? (
      <div className="layer-form">
        <Problem text={load.error} />
      </div>
    ) : (
      <p className="loading">Cargando…</p>
    );
  return <Close {...props} close={c} onChanged={setSaved} />;
}

function Close({ close: c, state, onChanged, onDone, onOpenCard }: { close: VideoConsolidation; state: LearnState; onChanged: (c: VideoConsolidation) => void; onDone: () => void; onOpenCard: (id: number) => void }) {
  const s = c.session;
  const { busy, error, act } = useAct();
  const [asked, setAsked] = useState(false);
  const reread = () => void act(() => tools.getVideoClose(s.id), onChanged);
  const made = c.candidates.filter((x) => x.itemId !== null);
  const next = c.followUps.find((f) => !f.doneAt);
  const notes = s.notes.filter((n) => !n.archivedAt);
  return (
    <div className="split" data-domain="study">
      <div className="stage word-stage">
        <Big>{s.sourceTitle}</Big>
        <p className="stage-note">
          {Math.round(s.activeSeconds / 60)} min de vídeo. Verlo no cuenta como aprendido: cuenta lo que recuerdes después.
        </p>
      </div>
      <div className="split-info">
        <h1>¿Qué te llevas?</h1>
        <Ideas close={c} onChanged={onChanged} />
        <section aria-label="Volver a recordarlo">
          <h2>Volver a recordarlo</h2>
          {next ? (
            <p role="status">Practicar te lo recordará {whenLabel(`${next.dueOn}T12:00:00`)}.</p>
          ) : (
            <>
              <p>Unas preguntas sobre este vídeo, sin mirar tus notas.</p>
              <div className="row" role="group" aria-label="Cuándo">
                {AGAIN.map((n) => (
                  <button key={n} type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.scheduleVideoFollowUp({ sessionId: s.id, inDays: n, date: null }), onChanged)}>
                    {n === 1 ? "Mañana" : `En ${n} días`}
                  </button>
                ))}
              </div>
            </>
          )}
        </section>
        <section aria-label="Tarjetas">
          <h2>Tarjetas</h2>
          {made.length > 0 && (
            <ul className="rows">
              {made.map((x) => (
                <li key={x.id}>
                  <button type="button" onClick={() => onOpenCard(x.itemId!)}>
                    <b>{x.itemTitle ?? x.title}</b>
                    <em>Creada</em>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <ProposalList proposals={c.candidates} state={state} onChanged={reread} />
          {asked && c.candidates.length === 0 && <p role="status">Nada que proponer: salen de las ideas que confirmes, tus notas, tus preguntas y las marcas.</p>}
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() =>
              void act(
                () => tools.proposeVideoCards(s.id),
                (x) => {
                  setAsked(true);
                  onChanged(x);
                },
              )
            }
          >
            Proponer tarjetas
          </button>
        </section>
        {(c.verifyNotes.length > 0 || c.sourceChecks.length > 0) && (
          <section aria-label="Por comprobar">
            <h2>Por comprobar</h2>
            <ToVerify notes={c.verifyNotes} onChanged={reread} />
            {c.sourceChecks.length > 0 && (
              <ul className="film-questions">
                {c.sourceChecks.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            )}
          </section>
        )}
        {s.reflection && (
          <section aria-label="Lo que escribiste">
            <h2>Lo que escribiste</h2>
            <p className="pre">{s.reflection}</p>
          </section>
        )}
        {notes.length > 0 && (
          <Fold summary={`Tus notas (${countOf(notes.length, "nota", "notas")})`}>
            <NoteList notes={notes} />
          </Fold>
        )}
        <p className="muted">Visto el {longDate(s.startedAt)}.</p>
        <Problem text={error} />
        <button type="button" className="btn-go" onClick={onDone}>
          Listo
        </button>
      </div>
    </div>
  );
}

/** The ideas noted while watching, to keep the ones that matter with the source. */
function Ideas({ close: c, onChanged }: { close: VideoConsolidation; onChanged: (c: VideoConsolidation) => void }) {
  const fresh = c.conceptProposals.filter((p) => !p.confirmed).map((p) => p.text);
  const [text, setText] = useState(fresh.join("\n"));
  const { busy, error, act } = useAct();
  const ideas = text.split("\n").map((x) => x.trim()).filter(Boolean);
  return (
    <section aria-label="Ideas principales">
      <h2>Ideas principales</h2>
      {c.mainConcepts.length > 0 && (
        <ul className="film-questions">
          {c.mainConcepts.map((x) => (
            <li key={x}>{x}</li>
          ))}
        </ul>
      )}
      <form
        className="mini-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void act(
            () => tools.confirmVideoIdeas(c.session.id, ideas),
            (next) => {
              setText("");
              onChanged(next);
            },
          );
        }}
      >
        <label>
          {fresh.length > 0 ? "Las que apuntaste. Quita o cambia las que quieras" : "Añade las que te lleves"}
          <textarea rows={3} value={text} placeholder="Una en cada línea" onChange={(e) => setText(e.target.value)} />
        </label>
        <Problem text={error} />
        <button type="submit" className="btn" disabled={busy || ideas.length === 0}>
          Guardar las ideas
        </button>
      </form>
    </section>
  );
}

export function ToVerify({ notes, onChanged, about }: { notes: VideoNote[]; onChanged: () => void; about?: (n: VideoNote) => string }) {
  const { busy, error, act } = useAct();
  return (
    <>
      <ul className="rows">
        {notes.map((n) => (
          <li key={n.id} className="row-line">
            <span>
              <b>{n.body}</b> {[about?.(n), n.display].filter(Boolean).join(", ")}
            </span>
            {n.verifiedAt ? (
              <em>✓ Comprobado</em>
            ) : (
              <button type="button" className="btn" disabled={busy} aria-label={`Ya he comprobado «${n.body}»`} onClick={() => void act(() => tools.verifyVideoNote(n.id), onChanged)}>
                Ya lo he comprobado
              </button>
            )}
          </li>
        ))}
      </ul>
      <Problem text={error} />
    </>
  );
}

export function NoteList({ notes }: { notes: VideoNote[] }) {
  return (
    <ul className="rows">
      {notes.map((n) => (
        <li key={n.id} className="row-line">
          <span>
            <b>{n.body}</b> {n.kind !== "note" && NOTE[n.kind]}
          </span>
          <span>{n.display}</span>
        </li>
      ))}
    </ul>
  );
}
