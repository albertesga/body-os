// What the day has, by hour. Each one can be brought to the top, also what is already done.
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import { hourText } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import type { Zone } from "../../shared/zones";
import { DishPhoto } from "../food/DishPhoto";
import type { Look } from "../calendar/activities";
import { domainLook } from "../learn/labels";
import type { DayItem } from "./day";

export function DayLine(props: {
  items: DayItem[];
  /** The one at the top of the screen. */
  current?: string;
  zone: Zone;
  /** First exercise of the session. */
  exercise?: Exercise;
  sessionNote: string;
  /** Drawing and colour of an activity without exercises, like padel. */
  activity?: Look;
  /** Topic of a study session, to draw it. */
  topicOf: (b: StudyBlock) => string;
  /** Without it the day is only shown: a workout in progress does not give up its place. */
  onPick?: (id: string) => void;
}) {
  const { onPick } = props;
  return (
    <ol className="dayline" aria-label="Tu día">
      {props.items.map((i) => {
        const at = i.at === null ? "" : hourText(i.at);
        const skipped = (i.kind === "meal" && i.meal.status === "skipped") || (i.kind === "study" && i.block.status === "skipped");
        const what = i.kind === "meal" ? i.meal.slot_name : i.kind === "study" ? i.block.title : sessionName(i.entry.title);
        const done = !i.pending || undefined;
        const art = i.kind === "activity" ? props.activity?.art : props.exercise;
        const length = i.kind === "study" ? i.block.duration_min : i.kind === "activity" && i.entry.planned_duration_s ? Math.round(i.entry.planned_duration_s / 60) : 0;
        const minutes = length > 0 ? `${length} min` : "";
        const body = (
          <>
            <span className="day-pic">
              {i.kind === "meal" ? <DishPhoto file={i.meal.photo} name={i.meal.name} /> : i.kind === "study" ? <span className="day-word">{props.topicOf(i.block)}</span> : art && <ExerciseArt exercise={art} decorative />}
            </span>
            <b>
              {!i.pending && !skipped && <span aria-hidden="true">✓ </span>}
              {at && `${at} `}
              {what}
              {!i.pending && <span className="sr-only">{skipped ? ", saltada" : i.kind === "meal" ? ", ya comida" : ", hecha"}</span>}
            </b>
            <span className="day-name" data-skipped={skipped || undefined}>
              {i.kind === "meal" ? i.meal.name : i.kind === "session" ? props.sessionNote : minutes}
            </span>
          </>
        );
        return (
          <li key={i.id} {...(i.kind === "meal" ? { "data-module": "food" } : i.kind === "study" ? { "data-domain": domainLook(i.block.domain_id) } : { "data-zone": i.kind === "activity" ? props.activity?.zone : props.zone })}>
            {onPick ? (
              <button type="button" className="day-item" data-done={done} aria-current={i.id === props.current || undefined} onClick={() => onPick(i.id)}>
                {body}
              </button>
            ) : (
              <div className="day-item" data-done={done}>
                {body}
              </div>
            )}
          </li>
        );
      })}
    </ol>
  );
}
