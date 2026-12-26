// Por ordenar: what was jotted down and is not a card yet. Each note becomes a card, a source
// or nothing; until then it is not in any session.
import { useCallback, useState } from "react";
import { EmptyState } from "../../../app/EmptyState";
import type { Capture } from "../../../ipc/bindings/learn/Capture";
import type { Inbox } from "../../../ipc/bindings/learn/Inbox";
import type { InboxView } from "../../../ipc/bindings/learn/InboxView";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import { tools } from "../../../ipc/learnTools";
import { addDays, todayIso } from "../../../shared/dates";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { CardForm } from "../CardForm";
import { domainLook, longDate, whenLabel } from "../labels";
import { CAPTURE } from "../toolLabels";
import { useRefresh } from "../useRefresh";
import { NoteLayer } from "./NoteLayer";

const VIEWS: { id: InboxView; label: string }[] = [
  { id: "pending", label: "Pendientes" },
  { id: "postponed", label: "Más tarde" },
  { id: "processed", label: "Ordenados" },
  { id: "archived", label: "Archivados" },
];
const EMPTY: Record<InboxView, string> = {
  pending: "No hay nada por ordenar.",
  postponed: "No has dejado nada para más tarde.",
  processed: "Todavía no has ordenado ningún apunte.",
  archived: "No hay apuntes archivados.",
};
const LATER = [
  { days: 1, label: "Mañana" },
  { days: 7, label: "En una semana" },
  { days: 30, label: "En un mes" },
  { days: null, label: "Sin fecha" },
];

export const noteName = (n: Capture) => n.title || n.content.split("\n")[0]!;

export function InboxTab(props: { state: LearnState; refresh: number; onJot: () => void; onOpenCard: (id: number) => void; onOpenSource: (id: number) => void; onChanged: () => void }) {
  const [view, setView] = useState<InboxView>("pending");
  const inbox = useLoad(useCallback(() => tools.listCaptures(view), [view]));
  useRefresh(props.refresh, inbox.reload);
  const [open, setOpen] = useState<number>();
  const [making, setMaking] = useState<Capture>();
  const [made, setMade] = useState<{ id: number; title: string }>();
  const { busy, error, act } = useAct();
  const reload = () => {
    inbox.reload();
    props.onChanged();
  };
  const d = inbox.data;
  const total = d ? Object.values(d.counts).reduce((a, n) => a + n, 0) : 0;
  if (!d) return inbox.error ? <Problem text={inbox.error} /> : <p className="loading">Cargando…</p>;
  if (total === 0 && !made)
    return (
      <EmptyState title="Aquí llega lo que apuntes" action={{ label: "Apuntar algo", onClick: props.onJot }}>
        Una palabra que has oído, una idea o un enlace. Se apunta en segundos desde cualquier pantalla y luego decides si se convierte en tarjeta.
      </EmptyState>
    );
  const views = VIEWS.filter((v) => v.id === "pending" || v.id === view || d.counts[v.id] > 0);
  return (
    <>
      {views.length > 1 && (
        <div className="find">
          <Picks label="Qué apuntes" value={view} onChange={setView} options={views.map((v) => ({ id: v.id, label: `${v.label} (${d.counts[v.id]})` }))} />
        </div>
      )}
      <Problem text={error} />
      {made && (
        <p className="banner banner-ok" role="status">
          «{made.title}» ya es una tarjeta.{" "}
          <button type="button" className="btn-text" onClick={() => props.onOpenCard(made.id)}>
            Ver la tarjeta
          </button>
        </p>
      )}
      {view === "pending" && <Repeated inbox={d} busy={busy} onJoin={(id, others) => void act(() => tools.mergeCaptures(id, others), reload)} />}
      {d.items.length === 0 && <p className="muted">{EMPTY[view]}</p>}
      <ul className="notes">
        {d.items.map((n) => (
          <Note
            key={n.id}
            note={n}
            busy={busy}
            onOpen={() => setOpen(n.id)}
            onMake={() => setMaking(n)}
            onMove={(change) => void act(() => tools.moveCapture(n.id, change), reload)}
          />
        ))}
      </ul>
      {open !== undefined && (
        <NoteLayer
          id={open}
          state={props.state}
          onClose={() => setOpen(undefined)}
          onChanged={reload}
          onMake={(n) => {
            setOpen(undefined);
            setMaking(n);
          }}
          onOpenCard={props.onOpenCard}
          onOpenSource={props.onOpenSource}
        />
      )}
      {making && (
        <CardForm
          state={props.state}
          start={{ from: "capture", id: making.id, domainId: making.domainId }}
          onClose={() => setMaking(undefined)}
          onSaved={(card) => {
            setMaking(undefined);
            setMade({ id: card.card.id, title: card.card.content.title });
            reload();
          }}
        />
      )}
    </>
  );
}

function Repeated({ inbox, busy, onJoin }: { inbox: Inbox; busy: boolean; onJoin: (id: number, others: number[]) => void }) {
  const groups = inbox.repeated.map((ids) => ids.flatMap((id) => inbox.items.find((n) => n.id === id) ?? [])).filter((g) => g.length > 1);
  return groups.map((g) => (
    <div key={g[0]!.id} className="fb notes-same">
      <p>
        {g.map((n) => `«${noteName(n)}»`).join(" y ")} parecen el mismo apunte.
      </p>
      <button type="button" className="btn" disabled={busy} onClick={() => onJoin(g[0]!.id, g.slice(1).map((n) => n.id))}>
        Juntarlos
      </button>
    </div>
  ));
}

function Note(props: { note: Capture; busy: boolean; onOpen: () => void; onMake: () => void; onMove: (change: Parameters<typeof tools.moveCapture>[1]) => void }) {
  const { note: n, busy } = props;
  const [later, setLater] = useState(false);
  const waits = n.status === "pending" || n.status === "postponed";
  const about = [
    CAPTURE[n.kind],
    n.sourceTitle || n.sourceNote,
    n.timestampDisplay && `minuto ${n.timestampDisplay}`,
    n.status === "postponed" ? (n.postponedUntil ? `vuelve ${whenLabel(`${n.postponedUntil}T12:00:00`)}` : "sin fecha") : longDate(n.createdAt),
  ].filter(Boolean);
  return (
    <li data-domain={n.domainId ? domainLook(n.domainId) : undefined}>
      <button type="button" className="note-open" onClick={props.onOpen}>
        <b>{noteName(n)}</b>
        <span>{about.join(", ")}</span>
        {n.url && <span>{n.url}</span>}
      </button>
      {waits &&
        (later ? (
          <div className="row" role="group" aria-label={`Cuándo vuelve «${noteName(n)}»`}>
            {LATER.map((o) => (
              <button key={o.label} type="button" className="btn" disabled={busy} onClick={() => props.onMove({ to: "later", until: o.days === null ? null : addDays(todayIso(), o.days) })}>
                {o.label}
              </button>
            ))}
            <button type="button" className="btn-text" onClick={() => setLater(false)}>
              Cancelar
            </button>
          </div>
        ) : (
          <div className="row">
            <button type="button" className="btn btn-primary" disabled={busy} onClick={props.onMake}>
              Crear tarjeta
            </button>
            {n.status === "pending" ? (
              <button type="button" className="btn" disabled={busy} onClick={() => setLater(true)}>
                Más tarde
              </button>
            ) : (
              <button type="button" className="btn" disabled={busy} onClick={() => props.onMove({ to: "waiting" })}>
                Traer ahora
              </button>
            )}
            <button type="button" className="btn" disabled={busy} onClick={() => props.onMove({ to: "archived" })}>
              Archivar
            </button>
          </div>
        ))}
      {n.status === "archived" && (
        <button type="button" className="btn" disabled={busy} onClick={() => props.onMove({ to: "waiting" })}>
          Recuperar
        </button>
      )}
    </li>
  );
}
