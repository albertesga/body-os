// What a source keeps inside: quotes, marks of a video and other texts. Nothing is deleted:
// what is taken away can be brought back.
import { useState, type ReactNode } from "react";
import type { AttachmentKind } from "../../../ipc/bindings/learn/AttachmentKind";
import type { AttachmentOrigin } from "../../../ipc/bindings/learn/AttachmentOrigin";
import type { SourcePart } from "../../../ipc/bindings/learn/SourcePart";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import type { VideoTimestamp } from "../../../ipc/bindings/learn/VideoTimestamp";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { clock, optionsOf, TEXT_KIND } from "../toolLabels";

export type PartProps = { sheet: SourceSheet; onChanged: (s: SourceSheet) => void };

export const ORIGIN: Record<AttachmentOrigin, string> = {
  user_provided: "Es mío o lo he escrito yo",
  lawful_source: "De un sitio que permite copiarlo",
  official_api: "De la propia plataforma",
};

/** Folded form that empties itself once saved. */
export function AddPart(props: { summary: string; action: string; busy: boolean; error?: string; onSubmit: () => void; children: ReactNode }) {
  return (
    <Fold summary={props.summary}>
      <form
        className="mini-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          props.onSubmit();
        }}
      >
        {props.children}
        <Problem text={props.error} />
        <button type="submit" className="btn btn-primary" disabled={props.busy}>
          {props.action}
        </button>
      </form>
    </Fold>
  );
}

/** Active parts, each with its button to take it away, and the ones taken away, folded. */
function Parts<T extends { id: number; archivedAt: string | null }>(props: Pick<PartProps, "onChanged"> & { part: SourcePart; items: T[]; name: (x: T) => string; show: (x: T) => ReactNode; actions?: (x: T) => ReactNode }) {
  const { items, part, name, show } = props;
  const { busy, error, act } = useAct();
  const set = (x: T, archived: boolean) => void act(() => tools.setSourcePartArchived(part, x.id, archived), props.onChanged);
  const row = (x: T) => (
    <li key={x.id} className="row-line">
      <div>{show(x)}</div>
      <span className="row">
        {!x.archivedAt && props.actions?.(x)}
        <button type="button" className="btn-text" disabled={busy} aria-label={`${x.archivedAt ? "Recuperar" : "Quitar"} «${name(x)}»`} onClick={() => set(x, !x.archivedAt)}>
          {x.archivedAt ? "Recuperar" : "Quitar"}
        </button>
      </span>
    </li>
  );
  const gone = items.filter((x) => x.archivedAt);
  return (
    <>
      <ul className="rows">{items.filter((x) => !x.archivedAt).map(row)}</ul>
      <Problem text={error} />
      {gone.length > 0 && (
        <Fold summary={`Quitadas (${gone.length})`}>
          <ul className="rows">{gone.map(row)}</ul>
        </Fold>
      )}
    </>
  );
}

const NO_QUOTE = { text: "", chapter: "", page: "", notes: "" };

export function Quotes({ sheet, onChanged }: PartProps) {
  const [q, setQ] = useState(NO_QUOTE);
  const { busy, error, act } = useAct();
  const id = sheet.detail.source.id;
  const set = (patch: Partial<typeof NO_QUOTE>) => setQ((x) => ({ ...x, ...patch }));
  return (
    <section aria-label="Citas">
      <h2>Citas</h2>
      <Parts
        onChanged={onChanged}
        part="excerpt"
        items={sheet.detail.excerpts}
        name={(x) => x.text.slice(0, 40)}
        show={(x) => (
          <>
            <blockquote>{x.text}</blockquote>
            <span>
              {[
                x.startSeconds !== null && `minuto ${clock(x.startSeconds)}`,
                x.chapter && (x.startSeconds === null ? `capítulo ${x.chapter}` : x.chapter),
                x.page && `página ${x.page}`,
                x.notes,
              ]
                .filter(Boolean)
                .join(", ")}
            </span>
          </>
        )}
      />
      <AddPart
        summary="Añadir una cita"
        action="Guardar la cita"
        busy={busy}
        error={error}
        onSubmit={() =>
          void act(
            () => tools.addSourceQuote(id, q),
            (next) => {
              setQ(NO_QUOTE);
              onChanged(next);
            },
          )
        }
      >
        <label>
          Texto, tal como está escrito
          <textarea rows={3} value={q.text} onChange={(e) => set({ text: e.target.value })} />
        </label>
        <div className="pair">
          <label>
            Capítulo
            <input value={q.chapter} onChange={(e) => set({ chapter: e.target.value })} />
          </label>
          <label>
            Página
            <input value={q.page} onChange={(e) => set({ page: e.target.value })} />
          </label>
        </div>
        <label>
          Nota tuya
          <input value={q.notes} onChange={(e) => set({ notes: e.target.value })} />
        </label>
      </AddPart>
    </section>
  );
}

export function Marks({ sheet, onChanged, onOpen }: PartProps & { onOpen?: (mark: VideoTimestamp) => void }) {
  const empty = { at: "", label: "", notes: "", chapter: false };
  const [m, setM] = useState(empty);
  const { busy, error, act } = useAct();
  const sourceId = sheet.detail.source.id;
  const chapters = new Set(sheet.player?.markers.filter((x) => x.kind === "chapter").map((x) => x.id));
  return (
    <section aria-label="Marcas">
      <h2>Marcas</h2>
      <Parts
        onChanged={onChanged}
        part="timestamp"
        items={sheet.detail.timestamps}
        name={(x) => x.label || x.display}
        show={(x) => (
          <>
            <b>
              {x.display} {x.label}
            </b>
            <span>{[chapters.has(x.id) && "capítulo", x.notes].filter(Boolean).join(", ")}</span>
          </>
        )}
        actions={
          onOpen &&
          ((x) => (
            <button type="button" className="btn" aria-label={`Ver desde ${x.display}`} onClick={() => onOpen(x)}>
              Ver desde aquí
            </button>
          ))
        }
      />
      <AddPart
        summary="Añadir una marca"
        action="Guardar la marca"
        busy={busy}
        error={error}
        onSubmit={() =>
          void act(
            () => tools.addSourceMark({ sourceId, kind: m.chapter ? "chapter" : "mark", at: m.at, label: m.label, notes: m.notes }),
            (next) => {
              setM(empty);
              onChanged(next);
            },
          )
        }
      >
        <div className="pair">
          <label>
            Minuto
            <input value={m.at} placeholder="12:30" onChange={(e) => setM({ ...m, at: e.target.value })} />
          </label>
          <label>
            Título
            <input value={m.label} onChange={(e) => setM({ ...m, label: e.target.value })} />
          </label>
        </div>
        <label>
          Nota
          <input value={m.notes} onChange={(e) => setM({ ...m, notes: e.target.value })} />
        </label>
        <label className="wk-check">
          <input type="checkbox" checked={m.chapter} onChange={(e) => setM({ ...m, chapter: e.target.checked })} />
          Aquí empieza un capítulo
        </label>
      </AddPart>
    </section>
  );
}

export function Texts({ sheet, onChanged }: PartProps) {
  const empty = { kind: "notes" as AttachmentKind, title: "", body: "", origin: "user_provided" as AttachmentOrigin, originUrl: "" };
  const [t, setT] = useState(empty);
  const { busy, error, act } = useAct();
  const id = sheet.detail.source.id;
  const kinds = optionsOf(TEXT_KIND).filter((k) => k.id !== "transcript");
  return (
    <section aria-label="Otros textos">
      <h2>Otros textos</h2>
      <Parts
        onChanged={onChanged}
        part="attachment"
        items={sheet.detail.attachments.filter((a) => a.kind !== "transcript" || a.archivedAt)}
        name={(x) => x.title || TEXT_KIND[x.kind]}
        show={(x) => (
          <Fold summary={x.title || TEXT_KIND[x.kind]}>
            <p className="muted">{[TEXT_KIND[x.kind], ORIGIN[x.origin], x.originUrl].filter(Boolean).join(". ")}</p>
            <p className="pre">{x.body}</p>
          </Fold>
        )}
      />
      <AddPart
        summary="Añadir un texto"
        action="Guardar el texto"
        busy={busy}
        error={error}
        onSubmit={() =>
          void act(
            () => tools.addSourceText(id, t),
            (next) => {
              setT(empty);
              onChanged(next);
            },
          )
        }
      >
        <div className="pair">
          <label>
            Qué es
            <select value={t.kind} onChange={(e) => setT({ ...t, kind: e.target.value as AttachmentKind })}>
              {kinds.map((k) => (
                <option key={k.id} value={k.id}>
                  {k.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            Título
            <input value={t.title} onChange={(e) => setT({ ...t, title: e.target.value })} />
          </label>
        </div>
        <label>
          Texto
          <textarea rows={5} value={t.body} onChange={(e) => setT({ ...t, body: e.target.value })} />
        </label>
        <OriginFields value={t} onChange={(patch) => setT({ ...t, ...patch })} />
      </AddPart>
    </section>
  );
}

type Origin = { origin: AttachmentOrigin; originUrl: string };

export function OriginFields({ value, onChange }: { value: Origin; onChange: (patch: Partial<Origin>) => void }) {
  return (
    <div className="pair">
      <label>
        De dónde sale
        <select value={value.origin} onChange={(e) => onChange({ origin: e.target.value as AttachmentOrigin })}>
          {optionsOf(ORIGIN).map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
      </label>
      {value.origin !== "user_provided" && (
        <label>
          Enlace de donde sale
          <input type="url" value={value.originUrl} onChange={(e) => onChange({ originUrl: e.target.value })} />
        </label>
      )}
    </div>
  );
}
