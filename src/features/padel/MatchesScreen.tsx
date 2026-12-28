// Padel matches: the next ones, the ones waiting for a result and the ones played.
import { useCallback, useEffect, useRef, useState } from "react";
import { EmptyState } from "../../app/EmptyState";
import { api } from "../../ipc/api";
import type { MatchSection } from "../../ipc/bindings/MatchSection";
import type { PadelMatch } from "../../ipc/bindings/PadelMatch";
import { capitalize } from "../../shared/capitalize";
import { useLoad } from "../../shared/useLoad";
import { outcomeLabel, setsText, versusText, whenPlayed } from "./labels";
import { MatchLayer } from "./MatchLayer";

/** `newest`: what is over reads from the last one back. */
const SECTIONS: { id: MatchSection; title: string; newest: boolean }[] = [
  { id: "awaiting-result", title: "Falta el resultado", newest: true },
  { id: "upcoming", title: "Próximos", newest: false },
  { id: "played", title: "Jugados", newest: true },
  { id: "skipped", title: "No jugados", newest: true },
];

export function MatchesScreen(props: { today: string }) {
  const { today } = props;
  const matches = useLoad(useCallback(() => api.listPadelMatches(today), [today]));
  const [open, setOpen] = useState<{ entryId?: number }>();
  const title = useRef<HTMLHeadingElement>(null);
  const { reload } = matches;
  // Once saved, the row it was opened from can be in another section, or gone: the focus goes to the title.
  const saved = useRef(false);
  useEffect(() => {
    if (open || !saved.current) return;
    saved.current = false;
    title.current?.focus();
  }, [open]);
  const all = matches.data;
  const add = () => setOpen({});

  return (
    <main className="page page-pad matches">
      <header className="page-head">
        <h1 ref={title} tabIndex={-1}>
          Partidos
        </h1>
        {all && all.length > 0 && (
          <button type="button" className="btn btn-primary" onClick={add}>
            Añadir partido
          </button>
        )}
      </header>
      {matches.error && (
        <p className="banner banner-error" role="alert">
          {matches.error}
        </p>
      )}
      {!all && !matches.error && <p className="loading">Cargando…</p>}
      {all?.length === 0 && (
        <EmptyState title="Aún no hay partidos" action={{ label: "Añadir partido", onClick: add }}>
          Apunta el próximo de pádel o uno que ya hayas jugado, con los rivales y el resultado.
        </EmptyState>
      )}
      {SECTIONS.map((s) => {
        const list = all?.filter((m) => m.section === s.id) ?? [];
        if (list.length === 0) return null;
        return (
          <section key={s.id} aria-labelledby={`matches-${s.id}`}>
            <h2 id={`matches-${s.id}`}>{s.title}</h2>
            <ul className="match-list">
              {(s.newest ? [...list].reverse() : list).map((m) => (
                <li key={m.calendar_entry_id}>
                  <MatchRow match={m} today={today} onOpen={() => setOpen({ entryId: m.calendar_entry_id })} />
                </li>
              ))}
            </ul>
          </section>
        );
      })}
      {open && (
        <MatchLayer
          today={today}
          entryId={open.entryId}
          onClose={() => setOpen(undefined)}
          onDone={() => {
            saved.current = true;
            setOpen(undefined);
            reload();
          }}
        />
      )}
    </main>
  );
}

function MatchRow(props: { match: PadelMatch; today: string; onOpen: () => void }) {
  const { match: m } = props;
  return (
    <button type="button" onClick={props.onOpen}>
      <span className="match-main">
        <strong>{versusText(m)}</strong>
        <span>{capitalize(whenPlayed(m, props.today))}</span>
        {m.description && <span className="match-text">{m.description}</span>}
      </span>
      {m.result ? (
        <span className="match-score" data-outcome={m.result.outcome}>
          <strong>{outcomeLabel(m.result.outcome)}</strong>
          {m.result.sets.length > 0 && <span>{setsText(m)}</span>}
        </span>
      ) : (
        m.section === "awaiting-result" && <span className="as-link">Añadir resultado</span>
      )}
    </button>
  );
}
