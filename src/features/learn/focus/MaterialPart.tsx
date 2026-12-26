// New material: the cards of the session, to look at them calmly or to make more.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { FocusScopeItem } from "../../../ipc/bindings/learn/FocusScopeItem";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { CardForm } from "../CardForm";
import { cardsText } from "../labels";
import { Big } from "../session/Frame";
import { FocusNotes } from "./FocusNotes";

export function MaterialPart({ session: s, state, onOpenCard }: { session: FocusSessionDetail; state: LearnState; onOpenCard: (id: number) => void }) {
  const { id } = s;
  const load = useLoad(useCallback(() => tools.getFocusCards(id), [id]));
  const [making, setMaking] = useState(false);
  const [elsewhere, setElsewhere] = useState<string>();
  const { busy, error, act } = useAct();
  const mark = (itemId: number, role: string) => void act(() => tools.markFocusCard({ sessionId: id, itemId, role }), load.reload);
  const c = load.data;
  const list = (items: FocusScopeItem[]) => (
    <ul className="rows">
      {items.map((i) => (
        <li key={i.id} className="row-line">
          <span>
            <b>{i.title}</b> {i.shortDefinition}
          </span>
          <div className="row">
            <button type="button" className="btn-text" aria-label={`Ver ${i.title}`} onClick={() => onOpenCard(i.id)}>
              Ver
            </button>
            <button type="button" className="btn" disabled={busy || i.studied} aria-label={`${i.title}: ${i.studied ? "mirada" : "ya la he mirado"}`} onClick={() => mark(i.id, "studied")}>
              {i.studied ? "✓ Mirada" : "Ya la he mirado"}
            </button>
          </div>
        </li>
      ))}
    </ul>
  );
  return (
    <div className="split">
      <div className="stage word-stage">
        <Big>{s.itemTitle ?? s.topicName ?? s.domainName}</Big>
        {c && <p className="stage-note">{c.newTotal > 0 ? `${cardsText(c.newTotal)} sin estudiar. Hoy, como mucho ${c.maxNewConcepts}.` : "No te queda nada nuevo aquí."}</p>}
      </div>
      <div className="split-info">
        <h1 className="ask">Mira lo nuevo con calma</h1>
        <p className="muted">Mirar una tarjeta no cuenta como recordarla: eso viene después.</p>
        <Problem text={error ?? load.error} />
        {elsewhere && (
          <p className="fb" role="status">
            «{elsewhere}» está en tu Biblioteca, pero es de otro tema y no entra en esta sesión.
          </p>
        )}
        {c && c.newItems.length > 0 && list(c.newItems)}
        <button type="button" className="btn" onClick={() => setMaking(true)}>
          Nueva tarjeta
        </button>
        {c && c.otherItems.length > 0 && <Fold summary={`Ya practicadas (${c.otherItems.length})`}>{list(c.otherItems)}</Fold>}
        <FocusNotes session={s} />
      </div>
      {making && (
        <CardForm
          state={state}
          domainId={s.domainId}
          onClose={() => setMaking(false)}
          onSaved={(card) => {
            setMaking(false);
            if (card.card.content.domainId === s.domainId) mark(card.card.id, "created");
            else setElsewhere(card.card.content.title);
          }}
        />
      )}
    </div>
  );
}
