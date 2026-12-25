// Fuentes: the user's books, videos and articles, apart from the ones that come with the topics.
import { useCallback, useState } from "react";
import { EmptyState } from "../../../app/EmptyState";
import type { SourceKind } from "../../../ipc/bindings/learn/SourceKind";
import type { SourceScope } from "../../../ipc/bindings/learn/SourceScope";
import type { SourceSummary } from "../../../ipc/bindings/learn/SourceSummary";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem } from "../../../shared/bits";
import { cardsText, countOf } from "../labels";
import { optionsOf, SOURCE } from "../toolLabels";
import { useRefresh } from "../useRefresh";

const PAGE = 100;

function aboutSource(s: SourceSummary): string {
  return [
    SOURCE[s.kind],
    s.author,
    s.archivedAt && "archivada",
    s.excerptCount > 0 && countOf(s.excerptCount, "cita", "citas"),
    s.timestampCount > 0 && countOf(s.timestampCount, "marca", "marcas"),
    s.cardCount > 0 && cardsText(s.cardCount),
  ]
    .filter(Boolean)
    .join(", ");
}

export function SourcesTab(props: { refresh: number; onOpen: (id: number) => void; onNew: () => void }) {
  const [scope, setScope] = useState<SourceScope>("own");
  const [kind, setKind] = useState<SourceKind | "">("");
  const [text, setText] = useState("");
  const [archived, setArchived] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const list = useLoad(useCallback(() => tools.listSources({ query: text.trim() || null, kind: kind || null, scope, includeArchived: archived, limit: limit + 1, offset: null }), [text, kind, scope, archived, limit]));
  useRefresh(props.refresh, list.reload);
  const filtering = !!(text.trim() || kind || archived);
  const all = list.data;
  return (
    <>
      <div className="find" role="search">
        <input type="search" aria-label="Buscar una fuente" placeholder="Buscar una fuente" value={text} onChange={(e) => setText(e.target.value)} />
        <Picks
          label="De quién"
          value={scope}
          onChange={setScope}
          options={[
            { id: "own", label: "Tuyas" },
            { id: "bundled", label: "De los temas" },
          ]}
        />
        <select aria-label="Qué tipo de fuente" value={kind} onChange={(e) => setKind(e.target.value as SourceKind | "")}>
          <option value="">De cualquier tipo</option>
          {optionsOf(SOURCE).map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
        <label className="wk-check">
          <input type="checkbox" checked={archived} onChange={(e) => setArchived(e.target.checked)} />
          También las archivadas
        </label>
      </div>
      <Problem text={list.error} />
      {!all && !list.error && <p className="loading">Cargando…</p>}
      {all?.length === 0 &&
        (scope === "own" && !filtering ? (
          <EmptyState title="Todavía no tienes fuentes" action={{ label: "Añadir una fuente", onClick: props.onNew }}>
            Un libro, un vídeo o un artículo del que quieras aprender. Guardas sus ideas y sus citas, y de ahí salen tarjetas que recuerdan de dónde vienen.
          </EmptyState>
        ) : (
          <p className="muted" role="status">
            {filtering ? "Ninguna fuente con esa búsqueda." : "Las fuentes de los temas llegan con sus tarjetas."}
          </p>
        ))}
      {all && all.length > 0 && (
        <ul className="rows">
          {all.slice(0, limit).map((s) => (
            <li key={s.id}>
              <button type="button" onClick={() => props.onOpen(s.id)}>
                <b>{s.title}</b>
                <span>{aboutSource(s)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {all && all.length > limit && (
        <button type="button" className="btn" onClick={() => setLimit((n) => n + PAGE)}>
          Ver más
        </button>
      )}
    </>
  );
}
