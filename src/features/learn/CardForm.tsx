// Creates or edits a card: what it is, what it means and an example. The rest is folded.
import { useCallback, useMemo, useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { CardOrigin } from "../../ipc/bindings/learn/CardOrigin";
import type { CardDetail } from "../../ipc/bindings/learn/CardDetail";
import type { CardType } from "../../ipc/bindings/learn/CardType";
import type { ItemInput } from "../../ipc/bindings/learn/ItemInput";
import type { JsonValue } from "../../ipc/bindings/serde_json/JsonValue";
import { tools } from "../../ipc/learnTools";
import { Fold } from "../../shared/Fold";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { cardLang } from "./labels";
import { GroupFields } from "./organize/GroupFields";
import { lines, TypeField } from "./TypeField";

const emptyCard = (domainId: string, cardTypeId: number): ItemInput => ({
  title: "", domainId, cardTypeId, subcategoryOptionId: null, tags: [], shortDefinition: "", explanation: "", ownExplanation: "", context: "", notes: "", relatedConcepts: [],
  typeFields: {}, personalExample: "", realWorldApplication: "", writingApplication: "", speakingApplication: "", relatedSkills: [], difficulty: null, confidence: null,
  nextReviewAt: null, examples: [{ id: null, kind: "example", text: "", translation: "" }], questions: [], citations: [], relatedItemIds: [], topicIds: [], collectionIds: [],
});
/** Kind a new card of each domain starts with. */
const USUAL: Record<string, string> = { english: "expression", history: "event", rhetoric: "technique", humor: "technique" };

/** Without empty examples or lines, and with what the exercises of English need. */
function cleaned(c: ItemInput, type: CardType | undefined): ItemInput {
  const has = (key: string) => type?.fields.some((f) => f.key === key && !f.archived);
  const fields = Object.fromEntries(
    Object.entries(c.typeFields)
      .map(([k, v]) => [k, Array.isArray(v) ? v.filter((x) => typeof x !== "string" || x.trim()) : v] as const)
      .filter(([, v]) => v !== null && v !== "" && !(Array.isArray(v) && v.length === 0)),
  );
  if (has("english_text") && !fields.english_text) fields.english_text = c.title.trim();
  return { ...c, title: c.title.trim(), shortDefinition: c.shortDefinition.trim() || lines(fields.spanish_meaning), typeFields: fields, examples: c.examples.filter((e) => e.text.trim()) };
}

/** What a new card starts from: a note or a proposal of a source, which stays linked to it. */
export type CardStart = CardOrigin & { domainId: string | null };

type Props = { state: LearnState; card?: CardDetail; start?: CardStart; /** Theme a new card starts with. */ domainId?: string; onSaved: (card: CardDetail) => void; onReload?: () => void; onClose: () => void };

export function CardForm(props: Props) {
  const types = useLoad(api.listCardTypes);
  const { from, id } = props.start ?? {};
  const domainId = props.start?.domainId ?? props.state.settings?.domains[0] ?? null;
  const filled = useLoad(useCallback(() => (from && id !== undefined ? tools.prepareCard({ from, id }, domainId, null) : Promise.resolve(null)), [from, id, domainId]));
  const error = types.error ?? filled.error;
  return (
    <Layer label={props.card ? "Editar tarjeta" : "Nueva tarjeta"} onClose={props.onClose}>
      {types.data && filled.data !== undefined ? (
        <Form {...props} types={types.data} filled={filled.data} />
      ) : error ? (
        <div className="layer-form">
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function Form(props: Props & { types: CardType[]; filled: ItemInput | null }) {
  const { state, types, card, start, filled } = props;
  const chosen = state.settings?.domains ?? [];
  const domains = state.domains.filter((d) => chosen.includes(d.id) || d.id === (card?.card.content ?? filled)?.domainId);
  const typesOf = (domainId: string) => types.filter((t) => (!t.archived || t.id === card?.card.content.cardTypeId) && (t.domainId === null || t.domainId === domainId));
  const usualOf = (domainId: string) => {
    const all = typesOf(domainId);
    return all.find((t) => t.key === USUAL[domainId]) ?? all.find((t) => t.domainId === domainId) ?? all[0];
  };
  const [c, setC] = useState<ItemInput>(() => {
    const domainId = domains.find((d) => d.id === props.domainId)?.id ?? domains[0]?.id ?? "";
    const given = card?.card.content ?? filled;
    return given ? { ...given, examples: given.examples.length > 0 ? given.examples : emptyCard("", 0).examples } : emptyCard(domainId, usualOf(domainId)?.id ?? 0);
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<{ text: string; stale: boolean }>();
  const type = types.find((t) => t.id === c.cardTypeId);
  const set = (patch: Partial<ItemInput>) => setC((x) => ({ ...x, ...patch }));
  const setField = (key: string, value: JsonValue) => setC((x) => ({ ...x, typeFields: { ...x.typeFields, [key]: value } }));
  const fields = useMemo(() => (type?.fields ?? []).filter((f) => !f.archived), [type]);
  const meaning = fields.find((f) => f.key === "spanish_meaning");
  const lang = cardLang(c.domainId);

  const save = async () => {
    setBusy(true);
    setError(undefined);
    try {
      props.onSaved(await api.saveCard({ id: card?.card.id ?? null, expectedVersion: card?.card.currentVersion ?? null, content: cleaned(c, type), ...(start && { origin: { from: start.from, id: start.id } }) }));
    } catch (e) {
      setError({ text: errorMessage(e), stale: isAppError(e) && e.kind === "stale" });
      setBusy(false);
    }
  };
  const example = (i: number, patch: Partial<ItemInput["examples"][number]>) => set({ examples: c.examples.map((e, k) => (k === i ? { ...e, ...patch } : e)) });
  return (
    <form
      className="card-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <h1>{card ? "Editar tarjeta" : "Nueva tarjeta"}</h1>
      {c.citations.some((x) => x.newSource || x.id === null) && <p className="muted">Guardará de dónde sale.</p>}
      <div className="pair">
        <label>
          Tema
          <select
            value={c.domainId}
            onChange={(e) => {
              const domainId = e.target.value;
              set({ domainId, ...(typesOf(domainId).some((t) => t.id === c.cardTypeId) ? {} : { cardTypeId: usualOf(domainId)?.id ?? 0 }) });
            }}
          >
            {domains.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Tipo
          <select value={c.cardTypeId} onChange={(e) => set({ cardTypeId: Number(e.target.value) })}>
            {typesOf(c.domainId).map((t) => (
              <option key={t.id} value={t.id}>
                {t.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      <label>
        {lang ? "En inglés" : "Título"}
        <input value={c.title} lang={lang} spellCheck={false} onChange={(e) => set({ title: e.target.value })} />
      </label>
      {meaning ? (
        <label>
          Qué significa
          <input value={lines(c.typeFields.spanish_meaning)} onChange={(e) => setField("spanish_meaning", e.target.value)} />
        </label>
      ) : (
        <label>
          Qué es, en una frase
          <textarea rows={2} value={c.shortDefinition} onChange={(e) => set({ shortDefinition: e.target.value })} />
        </label>
      )}
      {c.examples.map((x, i) => (
        <div key={i} className={lang ? "pair" : undefined}>
          <label>
            {c.examples.length > 1 ? `Ejemplo ${i + 1}` : "Un ejemplo"}
            <textarea rows={2} lang={lang} value={x.text} onChange={(e) => example(i, { text: e.target.value })} />
          </label>
          {lang && (
            <label>
              Su traducción
              <textarea rows={2} value={x.translation} onChange={(e) => example(i, { translation: e.target.value })} />
            </label>
          )}
        </div>
      ))}
      <button type="button" className="btn-text" onClick={() => set({ examples: [...c.examples, { id: null, kind: "example", text: "", translation: "" }] })}>
        Añadir otro ejemplo
      </button>
      <Fold summary="Más detalles">
        <div className="stack">
          {meaning && (
            <label>
              Definición
              <textarea rows={2} value={c.shortDefinition} onChange={(e) => set({ shortDefinition: e.target.value })} />
            </label>
          )}
          <label>
            Explicación
            <textarea rows={3} value={c.explanation} onChange={(e) => set({ explanation: e.target.value })} />
          </label>
          <label>
            Con tus palabras
            <textarea rows={3} value={c.ownExplanation} onChange={(e) => set({ ownExplanation: e.target.value })} />
          </label>
          {fields
            .filter((f) => f !== meaning)
            .map((f) => (
              <TypeField key={f.key} def={f} value={c.typeFields[f.key]} onChange={(v) => setField(f.key, v)} />
            ))}
          <label>
            Notas
            <textarea rows={3} value={c.notes} onChange={(e) => set({ notes: e.target.value })} />
          </label>
          <GroupFields value={c} domainId={c.domainId} onChange={set} />
        </div>
      </Fold>
      <footer>
        {error && (
          <div className="banner banner-error" role="alert">
            <p>{error.text}</p>
            {error.stale && props.onReload && (
              <button type="button" className="btn" onClick={props.onReload}>
                Ver la tarjeta actual
              </button>
            )}
          </div>
        )}
        <button type="button" className="btn-text" onClick={props.onClose}>
          Cancelar
        </button>
        <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
          {busy ? "Guardando…" : "Guardar"}
        </button>
      </footer>
    </form>
  );
}
