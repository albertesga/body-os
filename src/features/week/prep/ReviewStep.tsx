// The whole week day by day, with what overlaps and what is still waiting.
import type { ExternalEvent } from "../../../ipc/bindings/ExternalEvent";
import type { WeekPlan } from "../../../ipc/bindings/WeekPlan";
import { capitalize } from "../../../shared/capitalize";
import { addDays, dayLabel, hourText } from "../../../shared/dates";
import { isPadel } from "../../padel/labels";
import { layOut, UNTITLED } from "../layout";
import { colorVars } from "../palette";
import type { GridBlock } from "../WeekGrid";
import { waitingStudy, type Step } from "./prep";

export function ReviewStep(props: { plan: WeekPlan; blocks: GridBlock[]; allDay: ExternalEvent[]; onStep: (s: Step) => void }) {
  const { plan } = props;
  const placed = layOut(
    props.blocks.filter((b) => b.kind !== "draft" && b.kind !== "proposal" && b.state !== "skipped"),
    plan.week_start,
  );
  const clashes = placed.some((b) => b.overlaps);
  const padel = plan.unplaced.filter(isPadel).length;
  const left: { step: Step; text: string }[] = (
    [
      { step: "padel", n: padel, one: "1 partido sin hora", many: "partidos sin hora" },
      { step: "train", n: plan.unplaced.length - padel, one: "1 entreno sin hora", many: "entrenos sin hora" },
      { step: "study", n: waitingStudy(plan).length, one: "1 sesión de estudio sin hora", many: "sesiones de estudio sin hora" },
    ] as const
  ).flatMap((x) => (x.n === 0 ? [] : [{ step: x.step, text: x.n === 1 ? x.one : `${x.n} ${x.many}` }]));
  return (
    <>
      {left.length > 0 && (
        <ul className="plain-list" aria-label="Por colocar">
          {left.map((l) => (
            <li key={l.step}>
              <span>{l.text}</span>
              <button type="button" className="btn small" aria-label={`Colocar: ${l.text}`} onClick={() => props.onStep(l.step)}>
                Colocar
              </button>
            </li>
          ))}
        </ul>
      )}
      {clashes && <p className="banner banner-warn">Hay cosas que coinciden. Arrástralas en la semana para separarlas, o déjalas así.</p>}
      <ol className="prep-review">
        {Array.from({ length: 7 }, (_, i) => addDays(plan.week_start, i)).map((d) => {
          const ofDay = placed.filter((b) => b.date === d);
          const whole = props.allDay.filter((e) => e.date === d);
          return (
            <li key={d}>
              <h3>{capitalize(dayLabel(d))}</h3>
              {ofDay.length + whole.length === 0 ? (
                <p className="muted">Libre</p>
              ) : (
                <ul>
                  {whole.map((e) => (
                    <li key={e.key} data-outside="">
                      <span>Todo el día</span>
                      <span>
                        {e.title || UNTITLED}
                        <small>Del calendario {e.calendar}</small>
                      </span>
                    </li>
                  ))}
                  {ofDay.map((b) => (
                    <li key={b.id} style={colorVars(b.color)} data-outside={b.kind === "external" ? "" : undefined}>
                      <span>{hourText(b.start_min)}</span>
                      <span>
                        {b.title}
                        {b.kind === "external" && <small>Del calendario {b.calendar}</small>}
                        {b.overlaps && <small>Se solapa</small>}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          );
        })}
      </ol>
    </>
  );
}
