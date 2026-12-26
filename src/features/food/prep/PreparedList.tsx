import type { KeepingGuide } from "../../../ipc/bindings/food/KeepingGuide";
import type { PreparedEnd } from "../../../ipc/bindings/food/PreparedEnd";
import type { PreparedFood } from "../../../ipc/bindings/food/PreparedFood";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { dayLabel } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { roundText } from "../labels";
import { PLACES } from "../toolLabels";
import { Keeping } from "./PrepTab";

/** What is cooked and not finished: the day it was made, never a date the app works out. */
export function PreparedList(props: { prepared: PreparedFood[]; guide: KeepingGuide | undefined; onChanged: () => void }) {
  const { busy, error, act } = useAct();
  const finish = (id: number, end: PreparedEnd) => void act(() => foodApi.finishPrepared(id, end), props.onChanged);
  return (
    <>
      <Problem text={error} />
      <ul className="rows">
        {props.prepared.map((x) => {
          const sheet = props.guide?.sheets.find((s) => s.id === x.sheet_id);
          return (
            <li key={x.id}>
              <div className="row-line">
                <span>
                  <b>{x.name}</b>
                  {roundText(x.quantity_g)} g, {PLACES[x.storage].toLowerCase()}, cocinado el {dayLabel(x.cooked_on)}
                  {x.use_by && `. Lo quieres gastar antes del ${dayLabel(x.use_by)}`}
                  {x.note && `. ${x.note}`}
                </span>
                <div className="row">
                  <button type="button" className="btn" disabled={busy} aria-label={`${x.name}: comido`} onClick={() => finish(x.id, "eaten")}>
                    Comido
                  </button>
                  <button type="button" className="btn-text" disabled={busy} aria-label={`${x.name}: tirado`} onClick={() => finish(x.id, "thrown_away")}>
                    Tirado
                  </button>
                </div>
              </div>
              {sheet && props.guide && (
                <Fold summary="Cuánto aguanta, según su ficha">
                  <Keeping sheet={sheet} guide={props.guide} />
                </Fold>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}
