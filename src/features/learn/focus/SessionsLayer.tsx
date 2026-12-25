// Past sessions, the guided ones and those the user set up, and each of them.
import { useCallback, useState } from "react";
import type { FocusSessionSummary } from "../../../ipc/bindings/learn/FocusSessionSummary";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { countOf, domainLook, longDate } from "../labels";
import { FocusSummary, shownText } from "./FocusSummary";
import { minutesOf } from "./parts";

const PAGE = 50;

export function SessionsLayer(props: { onClose: () => void; onOpen: (id: number) => void }) {
  const [limit, setLimit] = useState(PAGE);
  const load = useLoad(useCallback(() => tools.listSessions({ domainId: null, limit }), [limit]));
  const done = (load.data ?? []).filter((s) => s.status === "completed");
  return (
    <Layer label="Sesiones anteriores" onClose={props.onClose}>
      <div className="wide-sheet narrow">
        <h1>Sesiones anteriores</h1>
        <Problem text={load.error} />
        {load.data && done.length === 0 && <p className="muted">Todavía no has terminado ninguna.</p>}
        <ul className="rows domain-rows">
          {done.map((s) => (
            <li key={s.id} data-domain={domainLook(s.domainId)}>
              <button type="button" onClick={() => props.onOpen(s.id)}>
                <b>{s.itemTitle ?? s.topicName ?? s.domainName}</b>
                <span>{lineOf(s)}</span>
                <em>{countOf(minutesOf(s.activeSeconds), "minuto", "minutos")}</em>
              </button>
            </li>
          ))}
        </ul>
        {load.data && load.data.length >= limit && (
          <button type="button" className="btn" onClick={() => setLimit(limit + PAGE)}>
            Ver más antiguas
          </button>
        )}
      </div>
    </Layer>
  );
}

const lineOf = (s: FocusSessionSummary) => [longDate(s.startedAt), ...shownText(s.results), s.newConcepts > 0 && countOf(s.newConcepts, "tarjeta nueva", "tarjetas nuevas")].filter(Boolean).join(". ");

export function PastSessionLayer(props: { id: number; onClose: () => void; onOpenCard: (id: number) => void }) {
  const { id } = props;
  const load = useLoad(useCallback(() => tools.getFocus(id), [id]));
  return (
    <Layer label="Sesión anterior" onClose={props.onClose}>
      {load.data ? (
        <FocusSummary session={load.data} onOpenCard={props.onOpenCard} />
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
