// Transcript of a video, as the user brought it: its pieces with their minute and the gaps it
// has. The chosen pieces become a quote and a proposal of card.
import { useState } from "react";
import type { AttachmentOrigin } from "../../../ipc/bindings/learn/AttachmentOrigin";
import type { Transcript } from "../../../ipc/bindings/learn/Transcript";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { AddPart, OriginFields, type PartProps } from "./SourceParts";

const EMPTY = { title: "", body: "", origin: "user_provided" as AttachmentOrigin, originUrl: "" };

export function Transcripts({ sheet, onChanged }: PartProps) {
  const [t, setT] = useState(EMPTY);
  const { busy, error, act } = useAct();
  const id = sheet.detail.source.id;
  return (
    <section aria-label="Transcripción">
      <h2>Transcripción</h2>
      {sheet.transcripts.map((x) => (
        <Pieces key={x.attachmentId} sheet={sheet} transcript={x} onChanged={onChanged} />
      ))}
      <AddPart
        summary={sheet.transcripts.length > 0 ? "Añadir otra transcripción" : "Añadir la transcripción"}
        action="Guardar el texto pegado"
        busy={busy}
        error={error}
        onSubmit={() =>
          void act(
            () => tools.addTranscript(id, t),
            (next) => {
              setT(EMPTY);
              onChanged(next);
            },
          )
        }
      >
        <OriginFields value={t} onChange={(patch) => setT({ ...t, ...patch })} />
        <div className="row">
          <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.pickTranscript(id, t.origin), (next) => next && onChanged(next))}>
            Elegir un fichero
          </button>
          <p>SRT, VTT o de texto. También puedes pegarla:</p>
        </div>
        <label>
          Transcripción
          <textarea rows={5} value={t.body} placeholder={"0:05 Primera frase\n0:12 Segunda frase"} onChange={(e) => setT({ ...t, body: e.target.value })} />
        </label>
      </AddPart>
    </section>
  );
}

function Pieces({ sheet, transcript: t, onChanged }: PartProps & { transcript: Transcript }) {
  const [chosen, setChosen] = useState<number[]>([]);
  const [done, setDone] = useState(false);
  const { busy, error, act } = useAct();
  const id = sheet.detail.source.id;
  const toggle = (n: number) => {
    setDone(false);
    setChosen((all) => (all.includes(n) ? all.filter((x) => x !== n) : [...all, n]));
  };
  // Each gap goes before the first piece that starts after it.
  const gapBefore = (seconds: number | null, previous: number | null) => (seconds === null ? undefined : t.gaps.find((g) => g.toSeconds <= seconds && (previous === null || g.toSeconds > previous)));
  return (
    <Fold summary={`${t.title || "Transcripción"} (${t.segments.length} ${t.segments.length === 1 ? "trozo" : "trozos"})`}>
      {t.gaps.length > 0 && <p className="muted">Le faltan trozos: se marcan donde están.</p>}
      <ul className="pieces">
        {t.segments.map((g, i) => {
          const gap = gapBefore(g.startSeconds, i > 0 ? t.segments[i - 1]!.startSeconds : null);
          return (
            <li key={g.id}>
              {gap && <p className="muted small">{gap.label}</p>}
              <label>
                <input type="checkbox" checked={chosen.includes(g.ordinal)} onChange={() => toggle(g.ordinal)} />
                <b>{g.startDisplay}</b>
                <span>
                  {g.speaker && `${g.speaker}: `}
                  {g.text}
                </span>
              </label>
            </li>
          );
        })}
      </ul>
      <Problem text={error} />
      {done && <p role="status">Guardado como cita, con su propuesta de tarjeta.</p>}
      <div className="row">
        <button
          type="button"
          className="btn"
          disabled={busy || chosen.length === 0}
          onClick={() =>
            void act(
              () => tools.quoteTranscript(id, t.attachmentId, [...chosen].sort((a, b) => a - b)),
              (next) => {
                setChosen([]);
                setDone(true);
                onChanged(next);
              },
            )
          }
        >
          Guardar lo elegido como cita
        </button>
        <button type="button" className="btn-text" disabled={busy} onClick={() => void act(() => tools.setSourcePartArchived("attachment", t.attachmentId, true), onChanged)}>
          Quitar la transcripción
        </button>
      </div>
    </Fold>
  );
}
