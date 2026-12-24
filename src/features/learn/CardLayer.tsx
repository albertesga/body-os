// Sheet of a card: what it says, what is known of it with the answers behind, and when it
// comes back.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { CardDetail } from "../../ipc/bindings/learn/CardDetail";
import type { Evidence } from "../../ipc/bindings/learn/Evidence";
import { Fold } from "../../shared/Fold";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { CardLinks } from "./card/CardLinks";
import { CardQuestions } from "./card/CardQuestions";
import { CardUses } from "./card/CardUses";
import { CardForm } from "./CardForm";
import { historicalText, isHistoricalDate } from "./dates";
import type { FocusStart } from "./focus/FocusSetupForm";
import { cardLang, countOf, domainLook, longDate, whenLabel } from "./labels";
import { Big } from "./session/Frame";
import { CHOICES, lines } from "./TypeField";

/** What each milestone of the engine means for the user. Having it in the library is not one. */
const KNOWN: Record<string, string> = {
  understood: "Explicarla con tus palabras",
  recognised: "Reconocerla",
  recalled: "Recordarla sin mirar",
  recalled_long: "Recordarla mucho después",
  applied: "Usarla",
  consolidated: "Consolidada",
};
const OUTCOME: Record<string, string> = { success: "acierto", partial: "a medias", fail: "fallo" };
const CHANGE: Record<string, string> = { create: "Creada", update: "Editada", restore: "Restaurada" };

type Leave = { onOpenCard: (id: number) => void; onStudy: (start: FocusStart) => void };

export function CardLayer(props: { id: number; state: LearnState; onClose: () => void } & Leave) {
  const { id } = props;
  const load = useLoad(useCallback(() => api.getCard(id), [id]));
  const [saved, setSaved] = useState<CardDetail>();
  const [editing, setEditing] = useState(false);
  const card = saved ?? load.data;
  return (
    <Layer label={card?.card.content.title ?? "Tarjeta"} onClose={props.onClose}>
      {card ? (
        <Card key={card.card.currentVersion} card={card} onChanged={setSaved} onEdit={() => setEditing(true)} onOpenCard={props.onOpenCard} onStudy={props.onStudy} />
      ) : load.error ? (
        <div className="layer-form">
          <p className="banner banner-error" role="alert">
            {load.error}
          </p>
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
      {editing && card && (
        <CardForm
          state={props.state}
          card={card}
          onClose={() => setEditing(false)}
          onSaved={(next) => {
            setSaved(next);
            setEditing(false);
          }}
          onReload={() => {
            setSaved(undefined);
            setEditing(false);
            load.reload();
          }}
        />
      )}
    </Layer>
  );
}

function evidenceText(e: Evidence): string {
  // The history does not say here whether it was recognised or recalled: the milestones do.
  const what = e.kind === "retrieval" ? "Preguntada" : "Practicada";
  return [what, e.outcome && OUTCOME[e.outcome], longDate(e.occurredAt)].filter(Boolean).join(", ");
}

function Card({ card, onChanged, onEdit, onOpenCard, onStudy }: { card: CardDetail; onChanged: (next: CardDetail) => void; onEdit: () => void } & Leave) {
  const { card: k } = card;
  const c = k.content;
  const lang = cardLang(c.domainId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const meaning = lines(c.typeFields.spanish_meaning);
  const milestones = card.milestones.filter((m) => KNOWN[m.key]);
  const has = (key: string) => milestones.some((m) => m.key === key && m.reached);
  const evidence = k.evidence.filter((e) => !e.corrected);
  const older = card.versions.filter((v) => v.versionNo !== k.currentVersion);
  const details = k.cardType.fields
    .filter((f) => !f.archived && !["spanish_meaning", "english_text"].includes(f.key))
    .map((f) => {
      const v = c.typeFields[f.key];
      const text = isHistoricalDate(v) ? historicalText(v) : f.kind === "choice" ? (CHOICES[lines(v)] ?? lines(v)) : lines(v);
      return { label: f.label, text };
    })
    .filter((f) => f.text);

  const run = async (op: () => Promise<CardDetail>) => {
    setBusy(true);
    setError(undefined);
    try {
      onChanged(await op());
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  const favorite = () =>
    run(async () => {
      const { isFavorite } = await api.setCardFavorite(k.id, !k.isFavorite);
      return { ...card, card: { ...k, isFavorite } };
    });
  const knows = has("recalled")
    ? has("applied")
      ? "La recuerdas y la has usado."
      : "La recuerdas. Te falta usarla."
    : has("applied")
      ? "La has usado. Te falta recordarla sin mirar."
      : has("recognised")
        ? "La reconoces. Te falta recordarla sin mirar."
        : evidence.length > 0
          ? "La has empezado. Aún no te sale."
          : "Todavía no la has estudiado.";
  return (
    <div className="split" data-domain={domainLook(c.domainId)}>
      <div className="stage word-stage">
        <Big lang={lang}>{c.title}</Big>
      </div>
      <div className="split-info">
        <h1 className="sr-only">{c.title}</h1>
        <p className="muted">
          {k.cardType.label}
          {k.archivedAt && ", archivada"}
        </p>
        <p className="ses-answer">{meaning || c.shortDefinition}</p>
        {meaning && c.shortDefinition && c.shortDefinition !== meaning && <p className="lead">{c.shortDefinition}</p>}
        {c.explanation && <p>{c.explanation}</p>}
        {c.ownExplanation && <p>{c.ownExplanation}</p>}
        {c.examples.map((e, i) => (
          <p key={i} className="fb">
            <b lang={lang}>{e.text}</b>
            {e.translation}
          </p>
        ))}
        {details.length > 0 && (
          <dl className="card-details">
            {details.map((f) => (
              <div key={f.label}>
                <dt>{f.label}</dt>
                <dd>{f.text}</dd>
              </div>
            ))}
          </dl>
        )}
        {c.notes && <p className="muted">{c.notes}</p>}
        <section aria-label="Qué sabes de ella">
          <h2>Qué sabes de ella</h2>
          <p role="status">
            {knows}
            {card.nextReviewAt && !k.archivedAt && ` Vuelve ${whenLabel(card.nextReviewAt)}.`}
          </p>
          <ul className="rows">
            {milestones.map((m) => (
              <li key={m.key} className="row-line">
                <b>{KNOWN[m.key]}</b>
                <em>{has(m.key) ? "✓ Sí" : "Todavía no"}</em>
              </li>
            ))}
          </ul>
          {evidence.length > 0 && (
            <Fold summary={`Se basa en ${countOf(evidence.length, "respuesta", "respuestas")}`}>
              <ul className="plain-list">
                {evidence.slice(0, 20).map((e) => (
                  <li key={e.id}>{evidenceText(e)}</li>
                ))}
              </ul>
            </Fold>
          )}
        </section>
        {!k.archivedAt && (
          <div className="row">
            <button type="button" className="btn" onClick={() => onStudy({ domainId: c.domainId, card: { id: k.id, title: c.title } })}>
              Practicarla ahora
            </button>
          </div>
        )}
        <CardUses card={card} onChanged={onChanged} />
        <CardLinks cardId={k.id} title={c.title} onOpenCard={onOpenCard} />
        <CardQuestions cardId={k.id} />
        {k.citations.length > 0 && (
          <Fold summary="Fuentes">
            <ul className="plain-list">
              {k.citations
                .filter((x) => !x.removedAt)
                .map((x) => (
                  <li key={x.id}>
                    {[x.source.title, x.source.author, x.source.publisher, x.page && `pág. ${x.page}`].filter(Boolean).join(", ")}
                    {x.source.url && <small> {x.source.url}</small>}
                  </li>
                ))}
            </ul>
          </Fold>
        )}
        {older.length > 0 && (
          <Fold summary="Versiones anteriores">
            <ul className="rows">
              {older.map((v) => (
                <li key={v.versionNo} className="row-line">
                  <span>
                    {CHANGE[v.changeKind] ?? "Editada"} el {longDate(v.createdAt)}
                  </span>
                  <button type="button" className="btn" disabled={busy} aria-label={`Volver a la versión ${v.versionNo}`} onClick={() => void run(() => api.restoreCardVersion(k.id, v.versionNo, k.currentVersion))}>
                    Volver a esta
                  </button>
                </li>
              ))}
            </ul>
          </Fold>
        )}
        {error && (
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        )}
        <div className="row">
          <button type="button" className="btn" disabled={busy} onClick={onEdit}>
            Editar
          </button>
          <button type="button" className="btn" disabled={busy} aria-pressed={k.isFavorite} onClick={() => void favorite()}>
            {k.isFavorite ? "★ Favorita" : "Marcar como favorita"}
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => void run(() => api.setCardArchived(k.id, !k.archivedAt))}>
            {k.archivedAt ? "Recuperar" : "Archivar"}
          </button>
        </div>
      </div>
    </div>
  );
}
