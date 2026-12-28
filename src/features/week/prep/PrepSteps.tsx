// The side column while a week is being prepared: one step at a time, each with what is already
// in the week. The grid beside it is the one of the Semana, so everything can be moved there.
import { useEffect, useRef, type ReactNode } from "react";
import type { ExternalEvent } from "../../../ipc/bindings/ExternalEvent";
import type { PlanIsland } from "../../../ipc/bindings/PlanIsland";
import type { ThemeColor } from "../../../ipc/bindings/ThemeColor";
import type { WeekPlan } from "../../../ipc/bindings/WeekPlan";
import { dayLabel, hourText } from "../../../shared/dates";
import { isFirstClick } from "../../../shared/firstClick";
import { isWorkshop } from "../../learn/labels";
import { useLearnState } from "../../learn/useLearnState";
import { isPadel } from "../../padel/labels";
import type { GridBlock } from "../WeekGrid";
import { OwnForm, PadelForm, WorkshopForm } from "./AddForm";
import { STEPS, suggestionsFor, type Added, type Step } from "./prep";
import { RepeatStep } from "./RepeatStep";
import { ReviewStep } from "./ReviewStep";

export type SetUp = "plan" | "food" | "learn";

const HEADINGS: Record<Step, { title: string; lead?: string }> = {
  repeat: { title: "¿Qué se repite?" },
  padel: { title: "¿Cuándo juegas?", lead: "Lo que tiene hora fija va primero." },
  own: { title: "¿Qué más quieres hacer?", lead: "Música, lectura, familia o lo que sea, en los días que quieras." },
  train: { title: "Tus entrenos" },
  study: { title: "Tu estudio" },
  meals: { title: "Tus comidas" },
  review: { title: "Así queda tu semana" },
};

export function PrepSteps(props: {
  step: Step;
  onStep: (s: Step) => void;
  plan: WeekPlan;
  today: string;
  blocks: GridBlock[];
  allDay: ExternalEvent[];
  defaultTheme: number | undefined;
  freeColor: ThemeColor;
  change: <T>(job: () => Promise<T>) => Promise<T>;
  /** `at`: the first thing added, if it has an hour. */
  onAdded: (text: string, at?: Added) => void;
  onOpenIsland: (i: PlanIsland) => void;
  onMatch: (entryId: number) => void;
  onSetUp: (what: SetUp) => void;
  /** Something is open over the step: it waits, with whatever is typed in it. */
  hidden: boolean;
  /** Lists of what waits for an hour, and the time per theme: the ones of the Semana. */
  trays: Record<"train" | "study" | "meals" | "time", ReactNode>;
  onDone: () => void;
}) {
  const { plan, step, today } = props;
  const title = useRef<HTMLHeadingElement>(null);
  const seen = useRef(step);
  useEffect(() => {
    if (seen.current === step) return;
    seen.current = step;
    title.current?.focus({ preventScroll: true });
    title.current?.closest("aside")?.scrollTo?.({ top: 0 });
  }, [step]);
  const learn = useLearnState().data;
  const workshops = learn?.status === "ready" ? learn.domains.filter((d) => isWorkshop(d.id) && learn.settings?.domains.includes(d.id)) : [];
  const at = STEPS.findIndex((s) => s.id === step);
  const next = STEPS[at + 1];
  const before = STEPS[at - 1];
  const added = (one: string, many: string) => (n: number, at?: Added) => props.onAdded(n === 1 ? one : `${n} ${many}`, at);

  const matches = [
    ...plan.islands.flatMap((i) => (i.session && isPadel({ kind: i.session.kind, title: i.title }) ? [{ id: i.session.calendar_entry_id, date: i.date, start: i.start_min as number | null }] : [])),
    ...plan.unplaced.filter(isPadel).map((s) => ({ id: s.calendar_entry_id, date: s.date, start: null })),
  ].sort((a, b) => a.date.localeCompare(b.date) || (a.start ?? 0) - (b.start ?? 0));
  const own = plan.islands.filter((i) => !i.session).sort((a, b) => a.date.localeCompare(b.date) || a.start_min - b.start_min);
  const training = plan.unplaced.some((s) => !isPadel(s)) || plan.islands.some((i) => i.session && !isPadel({ kind: i.session.kind, title: i.title }));

  // These keep what is ticked or typed in them while other steps are visited.
  const pane = (s: Step, children: ReactNode) => (
    <div className="prep-pane" hidden={step !== s}>
      {children}
    </div>
  );
  return (
    <section className="prep" aria-labelledby="prep-title" hidden={props.hidden}>
      <header>
        <h2 id="prep-title" ref={title} tabIndex={-1}>
          {HEADINGS[step].title}
        </h2>
        {HEADINGS[step].lead && <p className="muted">{HEADINGS[step].lead}</p>}
      </header>
      {pane("repeat", <RepeatStep plan={plan} today={today} change={props.change} onAdded={added("1 isla repetida", "islas repetidas")} />)}
      {pane(
        "padel",
        <>
          {matches.length > 0 && (
            <ul className="plain-list" aria-label="Partidos de la semana">
              {matches.map((m) => (
                <li key={m.id}>
                  <span>
                    {dayLabel(m.date)}, {m.start === null ? "sin hora" : hourText(m.start)}
                  </span>
                  <button type="button" className="btn small" aria-label={`${m.start === null ? "Poner hora" : "Cambiar"}: partido del ${dayLabel(m.date)}`} onClick={() => props.onMatch(m.id)}>
                    {m.start === null ? "Poner hora" : "Cambiar"}
                  </button>
                </li>
              ))}
            </ul>
          )}
          <PadelForm monday={plan.week_start} today={today} change={props.change} onAdded={added("1 partido añadido", "partidos añadidos")} />
        </>,
      )}
      {pane(
        "own",
        <>
          <OwnForm
            monday={plan.week_start}
            today={today}
            change={props.change}
            suggestions={suggestionsFor(workshops.length > 0)}
            themes={plan.themes}
            defaultTheme={props.defaultTheme}
            freeColor={props.freeColor}
            onAdded={added("1 isla añadida", "islas añadidas")}
          />
          {own.length > 0 && (
            <ul className="plain-list" aria-label="Ya en la semana">
              {own.map((i) => (
                <li key={i.id}>
                  <span>
                    {i.title}
                    <small>
                      {dayLabel(i.date)}, {hourText(i.start_min)}
                    </small>
                  </span>
                  <button type="button" className="btn small" aria-label={`Cambiar ${i.title}, ${dayLabel(i.date)}`} onClick={() => props.onOpenIsland(i)}>
                    Cambiar
                  </button>
                </li>
              ))}
            </ul>
          )}
        </>,
      )}
      {step === "train" && (training ? props.trays.train : <NotYet text="Esta semana no tienes entrenos en tu plan." action="Ir a tu plan" onClick={() => props.onSetUp("plan")} />)}
      {workshops.length > 0 &&
        pane(
          "study",
          workshops.map((d) => (
            <section key={d.id} className="prep-workshop" aria-label={d.name}>
              <h3>{d.name}</h3>
              <p className="muted">Una hora con un vídeo y su práctica. Cada día sigue por donde vas.</p>
              <WorkshopForm domain={d} monday={plan.week_start} today={today} change={props.change} onAdded={added(`1 sesión de ${d.name} añadida`, `sesiones de ${d.name} añadidas`)} />
            </section>
          )),
        )}
      {step === "study" && (plan.study.status === "off" ? <NotYet text="Aprender está sin configurar." action="Configurar Aprender" onClick={() => props.onSetUp("learn")} /> : props.trays.study)}
      {step === "meals" && (plan.meals_status === "off" ? <NotYet text="Comida está sin configurar." action="Configurar Comida" onClick={() => props.onSetUp("food")} /> : props.trays.meals)}
      {step === "review" && (
        <>
          <ReviewStep plan={plan} blocks={props.blocks} allDay={props.allDay} onStep={props.onStep} />
          {props.trays.time}
        </>
      )}
      <div className="prep-foot">
        {before && (
          <button type="button" className="btn btn-ghost" onClick={() => props.onStep(before.id)}>
            Anterior
          </button>
        )}
        <button type="button" className={`btn ${next ? "" : "btn-primary"}`} onClick={(e) => (next ? props.onStep(next.id) : isFirstClick(e) && props.onDone())}>
          {next ? "Siguiente" : "Ir a la semana"}
        </button>
      </div>
    </section>
  );
}

function NotYet(props: { text: string; action: string; onClick: () => void }) {
  return (
    <>
      <p className="muted">{props.text} Puedes seguir sin ello.</p>
      <button type="button" className="btn" onClick={props.onClick}>
        {props.action}
      </button>
    </>
  );
}
