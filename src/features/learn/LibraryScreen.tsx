// Biblioteca: every card, what waits to become one, where they come from, how they connect and
// the documentaries that come with the app.
import { useContext, useState } from "react";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { tools } from "../../ipc/learnTools";
import { useLoad } from "../../shared/useLoad";
import { Picks } from "../../shared/bits";
import { CardForm } from "./CardForm";
import { CardsTab } from "./CardsTab";
import { FilmsTab } from "./FilmsTab";
import type { LearnLayer } from "./LearnLayers";
import { MapTab } from "./map/MapTab";
import { InboxTab } from "./notes/InboxTab";
import { JotButton } from "./notes/JotButton";
import { JotContext } from "./notes/JotContext";
import { SourceForm } from "./sources/SourceForm";
import { SourcesTab } from "./sources/SourcesTab";
import { useRefresh } from "./useRefresh";

export type LibraryTab = "cards" | "inbox" | "sources" | "map" | "films";

const waiting = () => tools.countCaptures();

export function LibraryScreen(props: { state: LearnState; refresh: number; tab?: LibraryTab; onOpen: (l: LearnLayer) => void }) {
  const { state, refresh, onOpen } = props;
  const [tab, setTab] = useState<LibraryTab>(props.tab ?? "cards");
  const [creating, setCreating] = useState(false);
  const inbox = useLoad(waiting);
  useRefresh(refresh, inbox.reload);
  const jot = useContext(JotContext);
  const n = inbox.data?.pending ?? 0;
  const openCard = (id: number) => onOpen({ kind: "card", id });
  const openSource = (id: number) => onOpen({ kind: "source", id });
  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1>Biblioteca</h1>
        <div className="row">
          <JotButton />
          {(tab === "cards" || tab === "sources") && (
            <button type="button" className="btn" onClick={() => setCreating(true)}>
              {tab === "cards" ? "Nueva tarjeta" : "Nueva fuente"}
            </button>
          )}
        </div>
      </header>
      <div className="find">
        <Picks
          label="Qué ver"
          value={tab}
          onChange={setTab}
          options={[
            { id: "cards", label: "Tarjetas" },
            { id: "inbox", label: n > 0 ? `Por ordenar (${n})` : "Por ordenar" },
            { id: "sources", label: "Fuentes" },
            { id: "map", label: "Mapa" },
            { id: "films", label: "Documentales" },
          ]}
        />
      </div>
      {tab === "cards" && <CardsTab state={state} refresh={refresh} onOrganize={() => onOpen({ kind: "organize" })} onOpenCard={openCard} onOpenTopic={(domainId, moduleKey) => onOpen({ kind: "topic", domainId, moduleKey })} />}
      {tab === "inbox" && <InboxTab state={state} refresh={refresh} onJot={jot} onOpenCard={openCard} onOpenSource={openSource} onChanged={inbox.reload} />}
      {tab === "sources" && <SourcesTab refresh={refresh} onOpen={openSource} onNew={() => setCreating(true)} />}
      {tab === "map" && <MapTab state={state} refresh={refresh} onOpenCard={openCard} onOpenSource={openSource} onCards={() => setTab("cards")} />}
      {tab === "films" && <FilmsTab state={state} onOpenFilm={(key) => onOpen({ kind: "film", key })} />}
      {creating && tab === "cards" && (
        <CardForm
          state={state}
          onClose={() => setCreating(false)}
          onSaved={(card) => {
            setCreating(false);
            openCard(card.card.id);
          }}
        />
      )}
      {creating && tab === "sources" && (
        <SourceForm
          onClose={() => setCreating(false)}
          onSaved={(sheet) => {
            setCreating(false);
            openSource(sheet.detail.source.id);
          }}
        />
      )}
    </main>
  );
}
