import { useEffect, useState } from "react";
import { EmptyState } from "../../app/EmptyState";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { SearchHit } from "../../ipc/bindings/learn/SearchHit";
import type { SearchQuery } from "../../ipc/bindings/learn/SearchQuery";
import { formatNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { cardLang, domainLook, STATUS, STATUS_FILTERS, whenLabel } from "./labels";

const PAGE = 60;
const ALL: SearchQuery = {
  text: null, domainIds: [], cardTypeIds: [], statuses: [], tags: [], topicId: null, collectionId: null, createdFrom: null, createdTo: null, sourceKinds: [],
  reviewFrom: null, reviewTo: null, overdueBefore: null, favoritesOnly: false, own: null, includeArchived: false, onlyArchived: false, sort: "title", limit: PAGE, offset: 0,
};

type Filters = { text: string; domain: string; status: string; favorites: boolean; origin: "" | "own" | "app"; archived: boolean };
const NONE: Filters = { text: "", domain: "", status: "", favorites: false, origin: "", archived: false };

function queryOf(f: Filters, offset: number): SearchQuery {
  const text = f.text.trim();
  return {
    ...ALL,
    text: text || null,
    domainIds: f.domain ? [f.domain] : [],
    statuses: STATUS_FILTERS.find((s) => s.id === f.status)?.statuses ?? [],
    favoritesOnly: f.favorites,
    own: f.origin ? f.origin === "own" : null,
    onlyArchived: f.archived,
    sort: text ? "relevance" : "title",
    offset,
  };
}

/** The cards that match, page by page. What is typed waits a moment before it is searched. */
function useCards(f: Filters, refresh: number) {
  const [found, setFound] = useState<{ total: number; items: SearchHit[] }>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    const t = setTimeout(
      () =>
        api.searchCards(queryOf(f, 0)).then(
          (r) => {
            if (!live) return;
            setFound(r);
            setError(undefined);
          },
          (e) => live && setError(errorMessage(e)),
        ),
      f.text ? 180 : 0,
    );
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [f, refresh]);
  const more = async () => {
    try {
      const r = await api.searchCards(queryOf(f, found?.items.length ?? 0));
      setFound((now) => ({ total: r.total, items: [...(now?.items ?? []), ...r.items] }));
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return { found, error, more };
}

export function CardsTab(props: { state: LearnState; refresh: number; onOpenCard: (id: number) => void; onOpenTopic: (domainId: string, moduleKey: string) => void }) {
  const [f, setF] = useState<Filters>(NONE);
  const { found, error, more } = useCards(f, props.refresh);
  const change = (patch: Partial<Filters>) => setF((x) => ({ ...x, ...patch }));
  const chosen = props.state.settings?.domains ?? [];
  const domains = props.state.domains.filter((d) => chosen.includes(d.id));
  const filtering = Object.values(f).some(Boolean);
  if (found && found.total === 0 && !filtering) return <NoCards onOpenTopic={props.onOpenTopic} onArchived={() => change({ archived: true })} />;
  const check = (key: "favorites" | "archived", label: string) => (
    <label className="wk-check">
      <input type="checkbox" checked={f[key]} onChange={(e) => change({ [key]: e.target.checked })} />
      {label}
    </label>
  );
  return (
    <>
      <div className="find" role="search">
        <input type="search" aria-label="Buscar una tarjeta" placeholder="Buscar una tarjeta" value={f.text} onChange={(e) => change({ text: e.target.value })} />
        {domains.length > 1 && (
          <div className="picks-row" role="group" aria-label="De qué">
            <button type="button" aria-pressed={!f.domain} onClick={() => change({ domain: "" })}>
              Todo
            </button>
            {domains.map((d) => (
              <button key={d.id} type="button" aria-pressed={f.domain === d.id} onClick={() => change({ domain: d.id })}>
                {d.name}
              </button>
            ))}
          </div>
        )}
        <select aria-label="Qué sabes de ellas" value={f.status} onChange={(e) => change({ status: e.target.value })}>
          <option value="">Las sepas o no</option>
          {STATUS_FILTERS.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </select>
        <select aria-label="De dónde vienen" value={f.origin} onChange={(e) => change({ origin: e.target.value as Filters["origin"] })}>
          <option value="">Tuyas y de la app</option>
          <option value="own">Creadas por ti</option>
          <option value="app">De la app</option>
        </select>
        {check("favorites", "Favoritas")}
        {check("archived", "Archivadas")}
      </div>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!found && !error && <p className="loading">Cargando…</p>}
      {found && (
        <>
          <p className="muted" role="status">
            {found.total === 0 ? "Ninguna tarjeta con esa búsqueda." : `${formatNumber(found.total)} ${found.total === 1 ? "tarjeta" : "tarjetas"}`}
          </p>
          <ul className="card-list">
            {found.items.map((c) => (
              <li key={c.id}>
                <button type="button" data-domain={domainLook(c.domainId)} onClick={() => props.onOpenCard(c.id)}>
                  <i />
                  <span>
                    <b lang={cardLang(c.domainId)}>{c.title}</b>
                    <span>{c.shortDefinition}</span>
                    <span>{[c.archivedAt ? "Archivada" : STATUS[c.status], !c.archivedAt && c.nextReviewAt && `vuelve ${whenLabel(c.nextReviewAt)}`, c.isFavorite && "favorita"].filter(Boolean).join(", ")}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {found.items.length < found.total && (
            <button type="button" className="btn" onClick={() => void more()}>
              Ver más
            </button>
          )}
        </>
      )}
    </>
  );
}

const archived = () => api.searchCards({ ...ALL, onlyArchived: true, limit: 1 });

function NoCards(props: { onOpenTopic: (domainId: string, moduleKey: string) => void; onArchived: () => void }) {
  const path = useLoad(api.getLearnPath);
  const old = useLoad(archived);
  const d = path.data?.domains.find((x) => x.next);
  if (old.data && old.data.total > 0)
    return (
      <EmptyState title="Todas tus tarjetas están archivadas" action={{ label: "Ver las archivadas", onClick: props.onArchived }}>
        No salen en las sesiones ni en los repasos. Puedes recuperar las que quieras desde su ficha.
      </EmptyState>
    );
  return (
    <EmptyState title="Todavía no hay tarjetas" action={d?.next ? { label: `Empezar por «${d.next.title}»`, onClick: () => props.onOpenTopic(d.domainId, d.next!.key) } : undefined}>
      Una tarjeta es una idea para recordar: una expresión, un hecho o una técnica, con su explicación y un ejemplo. Llegan solas al estudiar un tema, y también puedes crear las tuyas.
    </EmptyState>
  );
}
