// "Cómo se hace": technique steps, usual mistakes, tips and requirements of the catalog, and the execution images
// (start and end position) with their credit. Images are line drawings painted with the theme colour
// through a CSS mask, so they read on light and dark backgrounds.
import type { Exercise } from "../../ipc/bindings/Exercise";
import { mediaUrl, ROLE_LABELS, shortCredit } from "./media";

export function ExerciseDemo(props: { exercise: Exercise; onOpenCredits?: () => void }) {
  const e = props.exercise;
  const media = (e.media ?? []).filter((m) => mediaUrl(m.file));
  const credits = [
    ...(media.length > 0 ? [`Ilustración: ${[...new Set(media.map(shortCredit))].join("; ")}`] : []),
    ...(e.clip ? [`Vídeo: ${shortCredit(e.clip)}`] : []),
  ];
  const note = media.find((m) => m.match === "similar")?.note_es;
  return (
    <section aria-labelledby="sheet-how" className="demo">
      <h3 id="sheet-how">Cómo se hace</h3>
      {e.technique.length > 0 && (
        <>
          <h4>Técnica</h4>
          <ol className="steps">
            {e.technique.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ol>
        </>
      )}
      {e.coaching && (
        <div className="coaching">
          <h4>Hazlo bien</h4>
          <ul className="mistakes">
            {e.coaching.mistakes.map((m) => (
              <li key={m.wrong}>
                <p className="wrong">
                  <span className="sr-only">Error: </span>
                  {m.wrong}
                </p>
                <p className="fix">
                  <span className="sr-only">Corrección: </span>
                  {m.fix}
                </p>
              </li>
            ))}
          </ul>
          <dl>
            <dt>Sale bien si</dt>
            <dd>{e.coaching.check}</dd>
            <dt>Para avanzar</dt>
            <dd>{e.coaching.advance}</dd>
            {e.coaching.on_court && (
              <>
                <dt>En la pista</dt>
                <dd>{e.coaching.on_court}</dd>
              </>
            )}
          </dl>
        </div>
      )}
      {(e.tips?.length ?? 0) > 0 && (
        <>
          <h4>Consejos</h4>
          <ul className="tips">
            {e.tips!.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ul>
        </>
      )}
      {e.requirements.length > 0 && (
        <>
          <h4>Requisitos técnicos</h4>
          <ul>
            {e.requirements.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ul>
        </>
      )}
      {media.length > 0 && (
        <>
          <div className="demo-frames">
            {media.map((m) => {
              const url = mediaUrl(m.file)!;
              return (
                <figure key={m.file} className="demo-frame">
                  <div
                    className="demo-img"
                    role="img"
                    aria-label={`${e.name.es}: ${ROLE_LABELS[m.role].toLowerCase()}`}
                    style={{ maskImage: `url("${url}")`, WebkitMaskImage: `url("${url}")` }}
                  />
                  <figcaption>{ROLE_LABELS[m.role]}</figcaption>
                </figure>
              );
            })}
          </div>
          {note && (
            <p className="banner banner-warn small" role="note">
              Imagen de una variante parecida: {note}
            </p>
          )}
        </>
      )}
      {credits.length > 0 && (
        <p className="muted small demo-credit">
          {credits.join(". ")}
          {props.onOpenCredits && (
            <>
              {" · "}
              <button type="button" className="link-text" onClick={props.onOpenCredits}>
                Créditos
              </button>
            </>
          )}
        </p>
      )}
    </section>
  );
}
