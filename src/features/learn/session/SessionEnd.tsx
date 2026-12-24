import type { LessonSummary } from "../../../ipc/bindings/learn/LessonSummary";
import { cardsText, whenLabel } from "../labels";

interface EndProps {
  againLabel: string;
  againBusy: boolean;
  againError?: string;
  onAgain: () => void;
  onLeave: () => void;
}

function End(props: EndProps & { title: string; lines: string[] }) {
  return (
    <div className="guided-full ses-end">
      <h1 className="big">{props.title}</h1>
      <div role="status">
        {props.lines.map((l) => (
          <p key={l}>{l}</p>
        ))}
      </div>
      {props.againError && (
        <p role="alert" className="fb">
          {props.againError}
        </p>
      )}
      <div className="row">
        <button type="button" autoFocus className="btn btn-on btn-xl" onClick={props.onLeave}>
          Terminar
        </button>
        <button type="button" className="btn btn-outline" disabled={props.againBusy} onClick={props.onAgain}>
          {props.againLabel}
        </button>
      </div>
    </div>
  );
}

/** Recalling a card seen minutes ago says little: it is told apart from the ones of other days. */
function newNote(s: LessonSummary): string | undefined {
  if (s.newAsked === 0) return undefined;
  if (s.newAsked === s.asked) return "Son tarjetas de hoy: el próximo repaso dirá cuáles se quedan.";
  return `De otros días, ${s.recalled - s.newRecalled} de ${s.asked - s.newAsked}. De las nuevas de hoy, ${s.newRecalled} de ${s.newAsked}.`;
}

/** What a session left: recalled without looking, new cards and the next review. No scores. */
export function StudyEnd(props: Omit<EndProps, "againLabel"> & { summary?: LessonSummary; error?: string; onRetry: () => void }) {
  const { summary: s, error, onRetry, ...rest } = props;
  if (error)
    return (
      <div role="alert" className="guided-full">
        <p>Tus respuestas están guardadas, pero no se ha podido cerrar la sesión: {error}</p>
        <div className="row">
          <button type="button" autoFocus className="btn btn-on btn-xl" onClick={onRetry}>
            Reintentar
          </button>
          <button type="button" className="btn btn-outline" onClick={props.onLeave}>
            Salir
          </button>
        </div>
      </div>
    );
  if (!s) return <p className="loading">Guardando la sesión…</p>;
  const lines = [
    newNote(s),
    s.newCards.length > 0 && `${cardsText(s.newCards.length)} ${s.newCards.length === 1 ? "nueva" : "nuevas"} en marcha.`,
    s.nextReview && `El próximo repaso es ${whenLabel(s.nextReview.dueAt)}: «${s.nextReview.title}».`,
    s.goal && `${s.goal.title}: ${s.goal.current} de ${s.goal.target}.`,
  ].filter((l): l is string => !!l);
  return <End {...rest} title={s.asked === 0 ? "Hoy todo ha sido práctica" : `Has recordado ${s.recalled} de ${s.asked} sin mirar`} lines={lines} againLabel="Otra sesión corta" />;
}

/** End of a single exercise or of the reviews of the day. */
export function RoundEnd(props: Omit<EndProps, "againLabel"> & { review: boolean; title: string; score: { right: number; total: number } }) {
  const { review, title, score, ...rest } = props;
  if (review) return <End {...rest} title={score.total === 0 ? "Repasos hechos" : `Has recordado ${score.right} de ${score.total} sin mirar`} lines={["Cada pregunta ya tiene su próxima fecha."]} againLabel="Ver si quedan más" />;
  return <End {...rest} title={score.total === 0 ? "Práctica guardada" : `${score.right} de ${score.total} a la primera`} lines={[title]} againLabel="Otra ronda" />;
}
