// Sheet of a documentary. It is played here only when the user asks for it, and having seen it
// does not count as learnt: its questions and its topic come next.
import { useState } from "react";
import { api } from "../../ipc/api";
import type { Documentary } from "../../ipc/bindings/learn/Documentary";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { Layer } from "../../shared/Layer";
import { formatNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { FilmNotice, FilmStage, Outside, useFilmPlayer } from "./FilmPlayer";
import { DOCUMENTARY, domainLook, isWorkshop, LANGUAGES, lengthText, longDate } from "./labels";
import type { StudyTarget } from "./session/SessionLayer";

export function FilmLayer(props: { filmKey: string; state: LearnState; onStudy: (t: StudyTarget) => void; onClose: () => void }) {
  const catalog = useLoad(api.listDocumentaries);
  const film = catalog.data?.items.find((f) => f.key === props.filmKey);
  return (
    <Layer label={film?.title ?? "Documental"} onClose={props.onClose}>
      {film ? (
        <Film film={film} checkedOn={catalog.data!.checkedOn} state={props.state} onStudy={props.onStudy} />
      ) : catalog.data || catalog.error ? (
        <div className="layer-form">
          <p className="banner banner-error" role="alert">
            {catalog.error ?? "Este documental ya no está disponible."}
          </p>
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function Film({ film: f, checkedOn, state, onStudy }: { film: Documentary; checkedOn: string; state: LearnState; onStudy: (t: StudyTarget) => void }) {
  const p = useFilmPlayer(f);
  const [seen, setSeen] = useState(false);
  const topic = useTopicOf(f);
  const domain = state.domains.find((d) => d.id === f.domainId)?.name ?? "";

  const rating = f.filmaffinity?.rating;
  return (
    <div className="split" data-domain={domainLook(f.domainId)}>
      <FilmStage p={p} />
      <div className="split-info">
        <h1 className={p.player ? undefined : "sr-only"}>{f.title}</h1>
        <ul className="pills">
          {[domain, lengthText(f), DOCUMENTARY[f.kind], f.by, f.year, f.watch && LANGUAGES[f.watch.language]].filter(Boolean).map((p) => (
            <li key={String(p)}>{p}</li>
          ))}
        </ul>
        <p className="lead">{f.about}</p>
        {rating != null && (
          <p className="muted">
            {formatNumber(rating)} en FilmAffinity
            {f.filmaffinity?.votes ? `, con ${formatNumber(f.filmaffinity.votes)} votos` : ""}, el {longDate(checkedOn)}.
          </p>
        )}
        <FilmNotice p={p} />
        {f.watch && p.online && !p.playsHere && (
          <div className="row">
            <Outside p={p} />
          </div>
        )}
        {!f.watch && f.filmaffinity && (
          <button type="button" className="btn" onClick={() => p.open("info")}>
            Ver su página en FilmAffinity
          </button>
        )}
        {f.questions.length > 0 && (
          <section aria-label="Preguntas">
            <h2>{seen ? "Respóndelas de memoria, en voz alta" : "Mientras lo ves"}</h2>
            <ol className="film-questions">
              {f.questions.map((q) => (
                <li key={q}>{q}</li>
              ))}
            </ol>
          </section>
        )}
        {topic.title && <p>Va con el tema «{topic.title}».</p>}
        {topic.other && <p>Es de {domain}, que ahora no estudias. Se añade en Ajustes, Aprender.</p>}
        {seen ? (
          <>
            <p role="status">Verlo no cuenta como aprendido. Lo que se queda es lo que recuerdes al estudiar el tema.</p>
            {topic.key && (
              <button
                type="button"
                className="btn-go"
                onClick={() =>
                  onStudy(
                    isWorkshop(f.domainId) ? { kind: "workshop", domainId: f.domainId, moduleKey: topic.key } : { kind: "session", domainId: f.domainId, moduleKey: topic.key, minutes: state.session_minutes },
                  )
                }
              >
                {isWorkshop(f.domainId) ? "Practicar" : "Estudiar"} «{topic.title}»
              </button>
            )}
          </>
        ) : (
          <button type="button" className="btn-go" onClick={() => setSeen(true)}>
            Ya lo he visto
          </button>
        )}
      </div>
    </div>
  );
}

/** Topic of the path that goes with the film. The path only has the domains the user studies. */
function useTopicOf(f: Documentary): { key?: string; title?: string; other: boolean } {
  const path = useLoad(api.getLearnPath);
  const domain = path.data?.domains.find((d) => d.domainId === f.domainId);
  const topic = domain?.modules.find((m) => m.key === f.modules[0]);
  return { key: topic?.key, title: topic?.title, other: !!path.data && !domain };
}
