// Sheet of a source: what it is, what the user took from it and the cards that come from it.
import { useCallback, useState } from "react";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { CardPicker } from "../CardPicker";
import { countOf, longDate } from "../labels";
import { Big } from "../session/Frame";
import { SOURCE, VIDEO } from "../toolLabels";
import { ProposalList } from "./ProposalList";
import { SourceForm } from "./SourceForm";
import { Marks, Quotes, Texts } from "./SourceParts";
import { Transcripts } from "./Transcripts";

type Props = {
  id: number;
  state: LearnState;
  onClose: () => void;
  onOpenCard: (id: number) => void;
  /** Opens the video, at a second if one is given. */
  onWatch: (sourceId: number, at?: number) => void;
  /** Opens what was left of a video already watched. */
  onOpenWatched: (sessionId: number) => void;
};

export function SourceLayer(props: Props) {
  const { id } = props;
  const load = useLoad(useCallback(() => tools.getSource(id), [id]));
  const [saved, setSaved] = useState<SourceSheet>();
  const sheet = saved ?? load.data;
  return (
    <Layer label={sheet?.detail.source.title ?? "Fuente"} onClose={props.onClose}>
      {sheet ? (
        <Sheet {...props} sheet={sheet} onChanged={setSaved} />
      ) : load.error ? (
        <div className="layer-form">
          <Problem text={load.error} />
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function Sheet({ sheet, onChanged, ...props }: Props & { sheet: SourceSheet; onChanged: (s: SourceSheet) => void }) {
  const { detail: d, player } = sheet;
  const s = d.source;
  const [editing, setEditing] = useState(false);
  const [hint, setHint] = useState<string>();
  const { busy, error, act } = useAct();
  const web = !!s.url;
  const openOutside = (markId: number | null) => void act(() => tools.openSource(s.id, markId), (text) => setHint(text ?? undefined));
  const moved = player?.video.location === "local" && player.video.fileExists === false;
  /** The videos the app can show; the rest are seen in the browser. */
  const playsHere = !!player && (player.youtubeId !== null || (player.video.location === "local" && !moved));
  const facts: [string, string][] = [
    [player ? "Canal" : "Editorial o medio", s.publisher],
    ["Fecha de publicación", s.publishedOn],
    ["Duración", player?.video.durationDisplay ?? ""],
    ["Resumen", s.summary],
    ["Notas", s.personalNotes],
    ["Hasta qué punto te fías", s.reliabilityNotes],
    ["Enlace", s.url],
    ["Fichero", player?.video.fileName ?? ""],
  ];
  return (
    <div className="split" data-domain="study">
      <div className="stage word-stage">
        <Big>{s.title}</Big>
        {s.author && <p className="stage-note">{s.author}</p>}
      </div>
      <div className="split-info">
        <h1 className="sr-only">{s.title}</h1>
        <p className="muted">
          {player ? VIDEO[player.video.videoKind] : SOURCE[s.kind]}
          {s.archivedAt && ", archivada"}
        </p>
        {player && !moved && (
          <button type="button" className="btn-go" onClick={() => props.onWatch(s.id)}>
            Ver y tomar notas
          </button>
        )}
        {moved && (
          <div className="banner banner-warn" role="status">
            <p>«{player.video.fileName}» ya no está donde estaba.</p>
            <button type="button" className="btn" onClick={() => setEditing(true)}>
              Volver a elegirlo
            </button>
          </div>
        )}
        {s.mainConcepts.length > 0 && (
          <section aria-label="Ideas principales">
            <h2>Ideas principales</h2>
            <ul className="film-questions">
              {s.mainConcepts.map((x) => (
                <li key={x}>{x}</li>
              ))}
            </ul>
          </section>
        )}
        {facts.some(([, v]) => v) && (
          <dl className="card-details">
            {facts
              .filter(([, v]) => v)
              .map(([label, v]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{v}</dd>
                </div>
              ))}
          </dl>
        )}
        <Problem text={error} />
        {hint && <p role="status">{hint}</p>}
        <div className="row">
          {web && (
            <button type="button" className="btn" disabled={busy} onClick={() => openOutside(null)}>
              Abrir en el navegador
            </button>
          )}
          <button type="button" className="btn" onClick={() => setEditing(true)}>
            Editar
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.setSourceArchived(s.id, !s.archivedAt), onChanged)}>
            {s.archivedAt ? "Recuperar" : "Archivar"}
          </button>
        </div>
        <Proposals {...props} sheet={sheet} onChanged={onChanged} />
        <Quotes sheet={sheet} onChanged={onChanged} />
        {player && (
          <>
            <Marks sheet={sheet} onChanged={onChanged} onOpen={playsHere ? (m) => props.onWatch(s.id, m.seconds) : web ? (m) => openOutside(m.id) : undefined} />
            <Transcripts sheet={sheet} onChanged={onChanged} />
          </>
        )}
        <Texts sheet={sheet} onChanged={onChanged} />
        {sheet.sessions.length > 0 && (
          <Fold summary={`Veces que lo has visto (${sheet.sessions.length})`}>
            <ul className="rows">
              {sheet.sessions.map((v) => (
                <li key={v.id}>
                  <button type="button" disabled={v.endedAt === null} onClick={() => props.onOpenWatched(v.id)}>
                    <b>{longDate(v.startedAt)}</b>
                    <span>
                      {[`${Math.round(v.activeSeconds / 60)} min`, countOf(v.noteCount, "nota", "notas"), v.endedAt === null && "a medias"].filter(Boolean).join(", ")}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </Fold>
        )}
      </div>
      {editing && (
        <SourceForm
          sheet={sheet}
          onClose={() => setEditing(false)}
          onSaved={(next) => {
            setEditing(false);
            onChanged(next);
          }}
        />
      )}
    </div>
  );
}

/** Cards that could come from the source, and the ones that already did. */
function Proposals({ sheet, state, onChanged, onOpenCard }: Pick<Props, "state" | "onOpenCard"> & { sheet: SourceSheet; onChanged: (s: SourceSheet) => void }) {
  const id = sheet.detail.source.id;
  const [asked, setAsked] = useState<string>();
  const { busy, error, act } = useAct();
  const linked = [...new Map(sheet.detail.linkedItems.filter((l) => !l.removedAt).map((l) => [l.itemId, l])).values()];
  const reread = () => act(() => tools.getSource(id), onChanged);
  const propose = () =>
    act(
      () => tools.proposeCards(id),
      (next) => {
        const n = next.proposals.filter((p) => !sheet.proposals.some((old) => old.id === p.id)).length;
        setAsked(n > 0 ? `${countOf(n, "propuesta nueva", "propuestas nuevas")}.` : "Nada nuevo que proponer. Salen de las ideas principales, las citas y las marcas con título.");
        onChanged(next);
      },
    );
  return (
    <section aria-label="Tarjetas de esta fuente">
      <h2>Tarjetas de esta fuente</h2>
      {linked.length > 0 && (
        <ul className="rows">
          {linked.map((l) => (
            <li key={l.itemId}>
              <button type="button" onClick={() => onOpenCard(l.itemId)}>
                <b>{l.title}</b>
                <span>{[l.cardTypeLabel, l.page && `página ${l.page}`].filter(Boolean).join(", ")}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <ProposalList proposals={sheet.proposals} state={state} onChanged={() => void reread()} />
      <Problem text={error} />
      {asked && <p role="status">{asked}</p>}
      <div className="row">
        <button type="button" className="btn" disabled={busy} onClick={() => void propose()}>
          Proponer tarjetas
        </button>
      </div>
      <Fold summary="Añadirla a una tarjeta que ya tienes">
        <CardPicker
          label="Qué tarjeta sale también de aquí"
          disabled={busy}
          exclude={linked.map((l) => l.itemId)}
          onPick={(card) => void act(() => tools.linkSource({ sourceId: id, itemId: card.id, excerptId: null, timestampId: null, page: "", notes: "" }), onChanged)}
        />
      </Fold>
    </section>
  );
}
