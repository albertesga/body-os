// Sheet of a note: all it says and everything that can be done with it.
import { useCallback, useState } from "react";
import type { Capture } from "../../../ipc/bindings/learn/Capture";
import type { CaptureDetail } from "../../../ipc/bindings/learn/CaptureDetail";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { domainLook, longDate } from "../labels";
import { Big } from "../session/Frame";
import { CAPTURE } from "../toolLabels";
import { JotLayer } from "./JotLayer";

type Props = {
  id: number;
  state: LearnState;
  onClose: () => void;
  onChanged: () => void;
  onMake: (note: Capture) => void;
  onOpenCard: (id: number) => void;
  onOpenSource: (id: number) => void;
};

export function NoteLayer(props: Props) {
  const { id } = props;
  const load = useLoad(useCallback(() => tools.getCapture(id), [id]));
  return (
    <Layer label="Apunte" onClose={props.onClose}>
      {load.data ? (
        <Sheet
          {...props}
          detail={load.data}
          onSaved={() => {
            load.reload();
            props.onChanged();
          }}
        />
      ) : load.error ? (
        <div className="layer-form">
          <Problem text={load.error} />
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function Sheet({ detail, state, onSaved, ...props }: Props & { detail: CaptureDetail; onSaved: () => void }) {
  const n = detail.capture;
  const { busy, error, act } = useAct();
  const [editing, setEditing] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const waits = n.status === "pending" || n.status === "postponed";
  const leave = () => {
    props.onChanged();
    props.onClose();
  };
  const facts: [string, string | null | undefined][] = [
    ["Tema", state.domains.find((d) => d.id === n.domainId)?.name],
    ["De dónde sale", n.sourceTitle || n.sourceNote],
    ["Minuto", n.timestampDisplay],
    ["Enlace", n.url],
    ["Ejemplos", n.examples.join("\n")],
    ["Notas", n.notes],
  ];
  return (
    <div className="split" data-domain={domainLook(n.domainId)}>
      <div className="stage word-stage">
        <Big>{n.title || n.content}</Big>
      </div>
      <div className="split-info">
        <h1 className="sr-only">{n.title || "Apunte"}</h1>
        <p className="muted">
          {CAPTURE[n.kind]}, del {longDate(n.createdAt)}
          {n.status === "archived" && ", archivado"}
          {n.status === "processed" && ", ordenado"}
        </p>
        {n.title && <p className="lead">{n.content}</p>}
        {facts.some(([, v]) => v) && (
          <dl className="card-details">
            {facts
              .filter(([, v]) => v)
              .map(([label, v]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{v}</dd>
                </div>
              ))}
          </dl>
        )}
        {detail.cards.length > 0 && (
          <section aria-label="Tarjetas que han salido">
            <h2>Tarjetas que han salido</h2>
            <ul className="rows">
              {detail.cards.map((c) => (
                <li key={c.itemId}>
                  <button type="button" onClick={() => props.onOpenCard(c.itemId)}>
                    <b>{c.title}</b>
                    <span>{longDate(c.createdAt)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
        <Problem text={error} />
        {waits && (
          <button type="button" className="btn-go" onClick={() => props.onMake(n)}>
            Crear tarjeta
          </button>
        )}
        {deleting ? (
          <div className="row" role="group" aria-label="Borrar el apunte">
            <p>Se borra del todo.</p>
            <button type="button" className="btn btn-danger" disabled={busy} onClick={() => void act(() => tools.deleteCapture(n.id), leave)}>
              Borrar el apunte
            </button>
            <button type="button" className="btn-text" onClick={() => setDeleting(false)}>
              No, dejarlo
            </button>
          </div>
        ) : (
          <div className="row">
            {waits && (
              <button type="button" className="btn" onClick={() => setEditing(true)}>
                Editar
              </button>
            )}
            {n.sourceId !== null ? (
              <button type="button" className="btn" onClick={() => props.onOpenSource(n.sourceId!)}>
                Ver la fuente
              </button>
            ) : (
              waits && (
                <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.makeSourceFromCapture(n.id), onSaved)}>
                  Guardar como fuente
                </button>
              )
            )}
            <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.moveCapture(n.id, n.status === "archived" ? { to: "waiting" } : { to: "archived" }), leave)}>
              {n.status === "archived" ? "Recuperar" : "Archivar"}
            </button>
            {/* A note a card came from is where that card comes from: it can only be put away. */}
            {n.cardCount === 0 && (
              <button type="button" className="btn-text" onClick={() => setDeleting(true)}>
                Borrar
              </button>
            )}
          </div>
        )}
      </div>
      {editing && (
        <JotLayer
          note={n}
          onClose={() => setEditing(false)}
          onSaved={() => {
            setEditing(false);
            onSaved();
          }}
        />
      )}
    </div>
  );
}
