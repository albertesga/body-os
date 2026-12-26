import { useState } from "react";
import { api } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { useLoad } from "../../shared/useLoad";
import { plain } from "../food/labels";
import { countOf, DOCUMENTARY, domainLook, LANGUAGES, lengthText } from "./labels";

/** Longest film of each option, in minutes. */
const LENGTHS = [
  { id: "short", label: "Hasta 30 min", from: 0, to: 30 },
  { id: "medium", label: "De 30 a 60 min", from: 31, to: 60 },
  { id: "long", label: "Más de una hora", from: 61, to: Infinity },
];

/** Documentaries and films. Opening the tab asks nothing of the internet. */
export function FilmsTab(props: { state: LearnState; onOpenFilm: (key: string) => void }) {
  const catalog = useLoad(api.listDocumentaries);
  const [text, setText] = useState("");
  const [domain, setDomain] = useState("");
  const [length, setLength] = useState("");
  const [language, setLanguage] = useState("");
  if (catalog.error)
    return (
      <p className="banner banner-error" role="alert">
        {catalog.error}
      </p>
    );
  if (!catalog.data) return <p className="loading">Cargando…</p>;
  const { items } = catalog.data;
  const domains = props.state.domains.filter((d) => items.some((f) => f.domainId === d.id));
  const languages = [...new Set(items.map((f) => f.watch?.language).filter((l) => !!l))] as string[];
  const between = LENGTHS.find((l) => l.id === length);
  const found = items.filter(
    (f) =>
      (!domain || f.domainId === domain) &&
      (!language || f.watch?.language === language) &&
      (!between || (f.minutes !== null && f.minutes >= between.from && f.minutes <= between.to)) &&
      plain([f.title, f.about, f.by ?? ""].join(" ")).includes(plain(text.trim())),
  );
  return (
    <>
      <div className="find" role="search">
        <input type="search" aria-label="Buscar un documental" placeholder="Buscar un documental" value={text} onChange={(e) => setText(e.target.value)} />
        <div className="picks-row" role="group" aria-label="De qué">
          <button type="button" aria-pressed={!domain} onClick={() => setDomain("")}>
            Todo
          </button>
          {domains.map((d) => (
            <button key={d.id} type="button" aria-pressed={domain === d.id} onClick={() => setDomain(d.id)}>
              {d.name}
            </button>
          ))}
        </div>
        <select aria-label="Duración" value={length} onChange={(e) => setLength(e.target.value)}>
          <option value="">Cualquier duración</option>
          {LENGTHS.map((l) => (
            <option key={l.id} value={l.id}>
              {l.label}
            </option>
          ))}
        </select>
        {languages.length > 1 && (
          <select aria-label="Idioma" value={language} onChange={(e) => setLanguage(e.target.value)}>
            <option value="">Cualquier idioma</option>
            {languages.map((l) => (
              <option key={l} value={l}>
                {LANGUAGES[l] ?? l}
              </option>
            ))}
          </select>
        )}
      </div>
      <p className="muted" role="status">
        {found.length === 0 ? "Ninguno con esa búsqueda." : countOf(found.length, "título", "títulos")}
      </p>
      <ul className="films">
        {found.map((f) => (
          <li key={f.key}>
            <button type="button" data-domain={domainLook(f.domainId)} onClick={() => props.onOpenFilm(f.key)}>
              <span className="film-plate">
                <span className="big">{f.title}</span>
              </span>
              <small>{[!domain && domains.find((d) => d.id === f.domainId)?.name, lengthText(f), f.watch ? `${DOCUMENTARY[f.kind]} en ${f.watch.channel}` : DOCUMENTARY[f.kind], f.watch && f.watch.language !== "es" && LANGUAGES[f.watch.language]].filter(Boolean).join(", ")}</small>
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
