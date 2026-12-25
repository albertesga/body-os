// Finds a card by its title or its meaning, to use it in another place.
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { SearchHit } from "../../ipc/bindings/learn/SearchHit";
import { Problem } from "../../shared/bits";
import { cardLang } from "./labels";
import { searchOf } from "./search";

export function CardPicker(props: { label: string; domainId?: string; exclude?: number[]; disabled?: boolean; onPick: (card: SearchHit) => void }) {
  const [text, setText] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [error, setError] = useState<string>();
  const { domainId } = props;
  useEffect(() => {
    const words = text.trim();
    let live = true;
    const t = setTimeout(() => {
      if (!words) return setHits([]);
      api.searchCards(searchOf({ text: words, domainIds: domainId ? [domainId] : [], sort: "relevance", limit: 8 })).then(
        (r) => {
          if (!live) return;
          setHits(r.items);
          setError(undefined);
        },
        (e) => live && setError(errorMessage(e)),
      );
    }, 180);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [text, domainId]);
  const shown = hits.filter((h) => !props.exclude?.includes(h.id));
  return (
    <div className="card-picker">
      <label>
        {props.label}
        <input type="search" value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <Problem text={error} />
      {shown.length > 0 && (
        <ul className="rows">
          {shown.map((h) => (
            <li key={h.id}>
              <button
                type="button"
                disabled={props.disabled}
                onClick={() => {
                  setText("");
                  setHits([]);
                  props.onPick(h);
                }}
              >
                <b lang={cardLang(h.domainId)}>{h.title}</b>
                <span>{h.shortDefinition}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {text.trim() && shown.length === 0 && hits.length === 0 && <p className="muted small">Ninguna tarjeta con esas palabras.</p>}
    </div>
  );
}
