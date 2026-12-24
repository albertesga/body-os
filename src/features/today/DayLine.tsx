// What the day has, by hour. Each one can be brought to the top, also what is already done.
import type { Exercise } from "../../ipc/bindings/Exercise";
import { hourText } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import type { Zone } from "../../shared/zones";
import { DishPhoto } from "../food/DishPhoto";
import type { DayItem } from "./day";

export function DayLine(props: {
  items: DayItem[];
  /** The one at the top of the screen. */
  current?: string;
  zone: Zone;
  /** First exercise of the session. */
  exercise?: Exercise;
  sessionNote: string;
  /** Without it the day is only shown: a workout in progress does not give up its place. */
  onPick?: (id: string) => void;
}) {
  const { onPick } = props;
  return (
    <ol className="dayline" aria-label="Tu día">
      {props.items.map((i) => {
        const at = i.at === null ? "" : hourText(i.at);
        const skipped = i.kind === "meal" && i.meal.status === "skipped";
        const what = i.kind === "meal" ? i.meal.slot_name : sessionName(i.entry.title);
        const done = !i.pending || undefined;
        const body = (
          <>
            <span className="day-pic">
              {i.kind === "meal" ? <DishPhoto file={i.meal.photo} name={i.meal.name} /> : props.exercise && <ExerciseArt exercise={props.exercise} decorative />}
            </span>
            <b>
              {!i.pending && !skipped && <span aria-hidden="true">✓ </span>}
              {at && `${at} `}
              {what}
              {!i.pending && <span className="sr-only">{skipped ? ", saltada" : i.kind === "meal" ? ", ya comida" : ", hecha"}</span>}
            </b>
            <span className="day-name" data-skipped={skipped || undefined}>
              {i.kind === "meal" ? i.meal.name : props.sessionNote}
            </span>
          </>
        );
        return (
          <li key={i.id} {...(i.kind === "meal" ? { "data-module": "food" } : { "data-zone": props.zone })}>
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
