import { useEffect, useState } from "react";
import { EmptyState } from "../../app/EmptyState";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { SearchHit } from "../../ipc/bindings/learn/SearchHit";
import type { SearchQuery } from "../../ipc/bindings/learn/SearchQuery";
import { tools } from "../../ipc/learnTools";
import { formatNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { useLatest } from "../../shared/useLatest";
import { cardLang, domainLook, STATUS, STATUS_FILTERS, whenLabel } from "./labels";
import { groupsOf } from "./organize/groups";
import { searchOf } from "./search";
import { useRefresh } from "./useRefresh";

const PAGE = 60;

type Filters = { text: string; domain: string; status: string; /** `topic:3`, `collection:4` or `tag:viaje`. */ group: string; favorites: boolean; origin: "" | "own" | "app"; archived: boolean };
const NONE: Filters = { text: "", domain: "", status: "", group: "", favorites: false, origin: "", archived: false };

function queryOf(f: Filters, offset: number): SearchQuery {
  const text = f.text.trim();
  const [, kind, name = ""] = /^(topic|collection|tag):(.*)$/s.exec(f.group) ?? [];
  return searchOf({
    topicId: kind === "topic" ? Number(name) : null,
    collectionId: kind === "collection" ? Number(name) : null,
    tags: kind === "tag" ? [name] : [],
    limit: PAGE,
    text: text || null,
    domainIds: f.domain ? [f.domain] : [],
    statuses: STATUS_FILTERS.find((s) => s.id === f.status)?.statuses ?? [],
    favoritesOnly: f.favorites,
    own: f.origin ? f.origin === "own" : null,
    onlyArchived: f.archived,
    sort: text ? "relevance" : "title",
    offset,
  });
}

/** The cards that match, page by page. What is typed waits a moment before it is searched. */
function useCards(f: Filters, refresh: number) {
  const [found, setFound] = useState<{ total: number; items: SearchHit[] }>();
  const [error, setError] = useState<string>();
  const ask = useLatest();
  useEffect(() => {
    const wanted = ask();
    const t = setTimeout(
      () =>
        api.searchCards(queryOf(f, 0)).then(
          (r) => {
            if (!wanted()) return;
            setFound(r);
            setError(undefined);
          },
          (e) => wanted() && setError(errorMessage(e)),
        ),
      f.text ? 180 : 0,
    );
    return () => clearTimeout(t);
  }, [ask, f, refresh]);
  const more = async () => {
    const wanted = ask();
    try {
      const r = await api.searchCards(queryOf(f, found?.items.length ?? 0));
      if (wanted()) setFound((now) => ({ total: r.total, items: [...(now?.items ?? []), ...r.items] }));
    } catch (e) {
      if (wanted()) setError(errorMessage(e));
    }
  };
  return { found, error, more };
}

export function CardsTab(props: { state: LearnState; refresh: number; onOrganize: () => void; onOpenCard: (id: number) => void; onOpenTopic: (domainId: string, moduleKey: string) => void }) {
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
              <button key={d.id} type="button" aria-pressed={f.domain === d.id} onClick={() => change({ domain: d.id, group: "" })}>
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
        <GroupFilter value={f.group} domain={f.domain} refresh={props.refresh} onChange={(group) => change({ group })} />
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
          <div className="row">
            <p className="muted" role="status">
              {found.total === 0 ? "Ninguna tarjeta con esa búsqueda." : `${formatNumber(found.total)} ${found.total === 1 ? "tarjeta" : "tarjetas"}`}
            </p>
            <button type="button" className="btn-text" onClick={props.onOrganize}>
              Ordenar en temas y colecciones
            </button>
          </div>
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

const organization = () => tools.getOrganization();

/** The topics, collections and tags of the cards, in one list. Nothing until there are some. */
function GroupFilter({ value, domain, refresh, onChange }: { value: string; domain: string; refresh: number; onChange: (v: string) => void }) {
  const load = useLoad(organization);
  useRefresh(refresh, load.reload);
  const o = load.data;
  if (!o) return null;
  const parts = [
    { label: "Temas", options: groupsOf(o.topics.filter((t) => !domain || t.domainId === null || t.domainId === domain)).map((g) => ({ id: `topic:${g.id}`, text: g.option })) },
    { label: "Colecciones", options: groupsOf(o.collections).map((g) => ({ id: `collection:${g.id}`, text: g.option })) },
    { label: "Etiquetas", options: o.tags.map((t) => ({ id: `tag:${t.name}`, text: t.name })) },
  ].filter((p) => p.options.length > 0);
  if (parts.length === 0) return null;
  return (
    <select aria-label="Tema, colección o etiqueta" value={value} onChange={(e) => onChange(e.target.value)}>
      <option value="">En cualquier sitio</option>
      {parts.map((p) => (
        <optgroup key={p.label} label={p.label}>
          {p.options.map((x) => (
            <option key={x.id} value={x.id}>
              {x.text}
            </option>
          ))}
        </optgroup>
      ))}
    </select>
  );
}

const archived = () => api.searchCards(searchOf({ onlyArchived: true, limit: 1 }));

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
