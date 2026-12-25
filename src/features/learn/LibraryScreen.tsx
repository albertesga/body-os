// Biblioteca: every card, and the documentaries that come with the app.
import { useState } from "react";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { CardForm } from "./CardForm";
import { CardsTab } from "./CardsTab";
import { FilmsTab } from "./FilmsTab";

export function LibraryScreen(props: { state: LearnState; refresh: number; onOpenCard: (id: number) => void; onOpenFilm: (key: string) => void; onOpenTopic: (domainId: string, moduleKey: string) => void }) {
  const [tab, setTab] = useState<"cards" | "films">("cards");
  const [creating, setCreating] = useState(false);
  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1>Biblioteca</h1>
        {tab === "cards" && (
          <button type="button" className="btn" onClick={() => setCreating(true)}>
            Nueva tarjeta
          </button>
        )}
      </header>
      <div className="find">
        <div className="picks-row" role="group" aria-label="Qué ver">
          <button type="button" aria-pressed={tab === "cards"} onClick={() => setTab("cards")}>
            Tarjetas
          </button>
          <button type="button" aria-pressed={tab === "films"} onClick={() => setTab("films")}>
            Documentales
          </button>
        </div>
      </div>
      {tab === "cards" ? <CardsTab state={props.state} refresh={props.refresh} onOpenCard={props.onOpenCard} onOpenTopic={props.onOpenTopic} /> : <FilmsTab state={props.state} onOpenFilm={props.onOpenFilm} />}
      {creating && (
        <CardForm
          state={props.state}
          onClose={() => setCreating(false)}
          onSaved={(card) => {
            setCreating(false);
            props.onOpenCard(card.card.id);
          }}
        />
      )}
    </main>
  );
}
