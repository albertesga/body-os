// Sheet of a documentary. It is played here only when the user asks for it, and having seen it
// does not count as learnt: its questions and its topic come next.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Documentary } from "../../ipc/bindings/learn/Documentary";
import type { DocumentaryPage } from "../../ipc/bindings/DocumentaryPage";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { Layer } from "../../shared/Layer";
import { formatNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { useOnlineVideos } from "../../shared/useOnlineVideos";
import { DOCUMENTARY, domainLook, LANGUAGES, lengthText, longDate } from "./labels";
import { Big } from "./session/Frame";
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

/** The local page plays YouTube videos; the rest are seen on their own site. */
const playsHere = (f: Documentary) => f.watch?.url.startsWith("https://www.youtube.com/watch?v=") ?? false;

function Film({ film: f, checkedOn, state, onStudy }: { film: Documentary; checkedOn: string; state: LearnState; onStudy: (t: StudyTarget) => void }) {
  const online = useOnlineVideos();
  const [player, setPlayer] = useState<string>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [seen, setSeen] = useState(false);
  const topic = useTopicOf(f);
  const domain = state.domains.find((d) => d.id === f.domainId)?.name ?? "";

  const play = async () => {
    if (navigator.onLine === false) return setError("Parece que no hay conexión a internet.");
    setBusy(true);
    setError(undefined);
    try {
      setPlayer(await api.getDocumentaryPlayer(f.key));
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  const open = (page: DocumentaryPage) => api.openDocumentaryPage(f.key, page).catch((e) => setError(errorMessage(e)));
  const outside = f.watch && online && (
    <button type="button" className="btn btn-outline" onClick={() => void open("watch")}>
      Abrir en el navegador
    </button>
  );
  const rating = f.filmaffinity?.rating;
  return (
    <div className="split" data-domain={domainLook(f.domainId)}>
      <div className="stage word-stage film-stage">
        {player ? (
          <iframe
            className="player"
            src={player}
            title={f.title}
            sandbox="allow-scripts allow-same-origin allow-presentation"
            allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
            allowFullScreen
          />
        ) : online && playsHere(f) ? (
          <button type="button" className="play" aria-label={`Ver «${f.title}»`} disabled={busy} onClick={() => void play()}>
            <svg viewBox="0 0 24 24" width="64" height="64" fill="currentColor" aria-hidden="true">
              <path d="M7 4v16l14-8z" />
            </svg>
          </button>
        ) : (
          <span />
        )}
        {player ? (
          <div className="stage-foot">
            <p>¿No se ve el vídeo?</p>
            {outside}
            <button type="button" className="btn btn-outline" onClick={() => setPlayer(undefined)}>
              Cerrar el vídeo
            </button>
          </div>
        ) : (
          <Big>{f.title}</Big>
        )}
      </div>
      <div className="split-info">
        <h1 className={player ? undefined : "sr-only"}>{f.title}</h1>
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
        {error && (
          <div className="banner banner-error" role="alert">
            <p>{error}</p>
            {!player && outside}
          </div>
        )}
        {f.watch && !online && <p className="muted">Los vídeos de internet están apagados. Se encienden en Ajustes, Entrenamiento.</p>}
        {f.watch && online && playsHere(f) && !player && (
          <p className="muted small">
            Se ve en YouTube, en el canal de {f.watch.channel}, que recibirá tu dirección IP.{f.watch.until ? ` Disponible hasta el ${longDate(f.watch.until)}.` : ""}
          </p>
        )}
        {f.watch && !playsHere(f) && outside && <div className="row">{outside}</div>}
        {!f.watch && f.filmaffinity && (
          <button type="button" className="btn" onClick={() => void open("info")}>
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
              <button type="button" className="btn-go" onClick={() => onStudy({ kind: "session", domainId: f.domainId, moduleKey: topic.key, minutes: state.session_minutes })}>
                Estudiar «{topic.title}»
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
