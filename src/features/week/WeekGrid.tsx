// The seven columns by hour. Islands are drawn over them; dragging is wired by the screen.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type PointerEvent, type ReactNode, type RefObject } from "react";
import type { ExternalEvent } from "../../ipc/bindings/ExternalEvent";
import type { ThemeColor } from "../../ipc/bindings/ThemeColor";
import { addDays, dayLabel, durationText, hourText, weekdayName } from "../../shared/dates";
import { DAY_END, externalBlock, layOut, slotAt, UNTITLED, type Block, type Placed } from "./layout";
import { colorVars } from "./palette";

/** Pixels of one hour. */
const HOUR = 54;
/** A 15-minute island is still this tall, so that its line can be read. */
const MIN_HEIGHT = 17;

export type GridBlock = Block & {
  title: string;
  color?: ThemeColor;
  /** Already saved, a draft being edited or a suggestion waiting for an answer. */
  kind: "island" | "meal" | "study" | "external" | "draft" | "proposal";
  /** Name of the calendar of an event from outside. */
  calendar?: string;
  state?: "done" | "skipped";
  selected?: boolean;
  /** `false` for what is already done or recorded. */
  movable: boolean;
};

const STATE_TEXT = { island: { done: ", hecha", skipped: ", omitida" }, meal: { done: ", ya comida", skipped: ", saltada" }, study: { done: ", hecha", skipped: ", saltada" } };
const isSaved = (b: GridBlock): b is GridBlock & { kind: "island" | "meal" | "study" } => b.kind === "island" || b.kind === "meal" || b.kind === "study";

function blockLabel(b: Placed<GridBlock>): string {
  const what = b.kind === "proposal" ? "Propuesta: " : b.kind === "draft" ? "Sin guardar: " : "";
  const end = hourText(b.start_min + b.duration_min);
  const source = b.kind === "external" ? `, del calendario ${b.calendar}` : "";
  return `${what}${b.title}, ${dayLabel(b.date)}, de ${hourText(b.start_min)} a ${end}${source}${b.state && isSaved(b) ? STATE_TEXT[b.kind][b.state] : ""}${b.overlaps ? ", se solapa" : ""}`;
}

export function WeekGrid(props: {
  weekStart: string;
  today: string;
  nowMin: number;
  /** The islands of this week have arrived. */
  ready: boolean;
  /** First minute shown. */
  from: number;
  blocks: GridBlock[];
  /** Events of other calendars that last all day: over the hours. */
  allDay: ExternalEvent[];
  onAllDay: (e: ExternalEvent) => void;
  /** Island that takes the focus after a change. */
  focus?: { id: string };
  /** What was just added from the side column: brought into view without taking the focus. */
  reveal?: Pick<Block, "date" | "start_min">;
  areaRef: RefObject<HTMLDivElement | null>;
  onSelect: (b: GridBlock) => void;
  onEmpty: (day: number, min: number) => void;
  onDragStart: (e: PointerEvent, b: GridBlock, kind: "move" | "resize") => void;
  onKey: (e: KeyboardEvent, b: GridBlock) => void;
}) {
  const { from, weekStart, today, focus, areaRef, ready } = props;
  const scroll = useRef<HTMLDivElement>(null);
  const px = (min: number) => (min * HOUR) / 60;
  const days = Array.from({ length: 7 }, (_, i) => addDays(weekStart, i));
  const hours: number[] = [];
  for (let h = from + 60; h < DAY_END; h += 60) hours.push(h);
  const placed = layOut(props.blocks, weekStart);

  // Early mornings are usually empty: start at 07:00, unless an island comes before. Another
  // week keeps the hour on screen unless it would hide its first island. It is set before
  // painting, so the grid never jumps.
  const top = Math.max(0, px(Math.min(7 * 60, ...props.blocks.map((b) => b.start_min)) - from) - 12);
  const scrolled = useRef<string>(undefined);
  useLayoutEffect(() => {
    if (!ready || !scroll.current || scrolled.current === weekStart) return;
    scroll.current.scrollTop = scrolled.current === undefined ? top : Math.min(scroll.current.scrollTop, top);
    scrolled.current = weekStart;
  }, [ready, weekStart, top]);
  useEffect(() => {
    if (focus) {
      // The ids of the calendar can hold any character: compared, not put in a selector.
      const all = scroll.current?.querySelectorAll<HTMLElement>("[data-block]") ?? [];
      [...all].find((el) => el.dataset.block === focus.id)?.focus();
    }
  }, [focus]);

  // What was just drafted or proposed may be out of sight.
  const pending = placed.filter((b) => !isSaved(b)).map((b) => b.id)[0];
  useEffect(() => {
    if (pending) areaRef.current?.querySelector(`[data-block="${pending}"]`)?.scrollIntoView?.({ block: "nearest" });
  }, [pending, areaRef]);

  const { reveal } = props;
  const revealed = reveal && placed.find((b) => isSaved(b) && b.date === reveal.date && b.start_min === reveal.start_min)?.id;
  useEffect(() => {
    if (reveal && revealed) areaRef.current?.querySelector(`[data-block="${revealed}"]`)?.scrollIntoView?.({ block: "nearest" });
  }, [reveal, revealed, areaRef]);

  const text = (b: Placed<GridBlock>): ReactNode => (
    <>
      <span className="wk-name">
        {b.state === "done" && <span aria-hidden="true">✓ </span>}
        {b.title}
      </span>
      {b.duration_min >= 60 && (
        <small>
          {hourText(b.start_min)}
          {b.duration_min >= 75 && `, ${durationText(b.duration_min)}`}
        </small>
      )}
    </>
  );

  return (
    <div className="wk-scroll" ref={scroll}>
      <div className="wk-head-row wk-cols">
        <span />
        <div className="wk-days">
          {days.map((d) => (
          <div key={d} className="wk-day" aria-current={d === today ? "date" : undefined}>
            <b>{Number(d.slice(8))}</b> <span>{weekdayName(d).slice(0, 3)}</span>
          </div>
        ))}
        </div>
        {props.allDay.length > 0 && (
          <>
            <span className="wk-allday-name">Todo el día</span>
            <div className="wk-days">
              {days.map((d) => (
                <div key={d} className="wk-allday">
                  {props.allDay
                    .filter((e) => e.date === d)
                    .map((e) => (
                      <button
                        key={e.key}
                        type="button"
                        data-block={externalBlock(e)}
                        title={e.title || UNTITLED}
                        aria-label={`${e.title || UNTITLED}, ${dayLabel(d)}, todo el día, del calendario ${e.calendar}`}
                        onClick={() => props.onAllDay(e)}
                      >
                        {e.title || UNTITLED}
                      </button>
                    ))}
                </div>
              ))}
            </div>
          </>
        )}
      </div>
      <div className="wk-body wk-cols" style={{ height: px(DAY_END - from) }}>
        <div className="wk-hours" aria-hidden="true">
          {hours.map((h) => (
            <span key={h} style={{ top: px(h - from) }}>
              {hourText(h)}
            </span>
          ))}
        </div>
        <div
          ref={areaRef}
          className="wk-area"
          role="group"
          aria-label="Semana por horas"
          onClick={(e) => {
            if (e.target !== e.currentTarget && !(e.target as HTMLElement).classList.contains("wk-col")) return;
            const s = slotAt(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), from);
            if (s) props.onEmpty(s.day, s.min);
          }}
        >
          {days.map((d, i) => (
            <div key={d} className="wk-col" style={{ left: `calc(${i} * (100% + 3px) / 7)`, backgroundSize: `100% ${HOUR}px` }}>
              {d === today && props.nowMin >= from && <div className="wk-now" style={{ top: px(props.nowMin - from) }} data-testid="now" />}
            </div>
          ))}
          {placed.map((b) => (
            <div
              key={b.id}
              data-block={b.id}
              className="wk-island"
              data-kind={b.kind}
              data-state={b.state}
              data-selected={b.selected || undefined}
              data-overlaps={b.overlaps || undefined}
              data-short={b.duration_min < 45 || undefined}
              data-fixed={!b.movable || undefined}
              style={{
                ...colorVars(b.color),
                top: px(b.start_min - from) + 1,
                height: Math.max(MIN_HEIGHT, px(b.duration_min) - 2),
                left: `calc(${b.day} * (100% + 3px) / 7 + ${b.lane} * ((100% - 18px) / 7 / ${b.lanes}))`,
                width: `calc((100% - 18px) / 7 / ${b.lanes} - ${b.lanes > 1 ? 2 : 0}px)`,
              }}
              {...(isSaved(b) || b.kind === "external"
                ? {
                    role: "button",
                    tabIndex: 0,
                    onClick: () => props.onSelect(b),
                    onKeyDown: (e: KeyboardEvent) => props.onKey(e, b),
                    onPointerDown: (e: PointerEvent) => b.movable && props.onDragStart(e, b, "move"),
                  }
                : { role: "img" })}
              aria-label={blockLabel(b)}
              title={blockLabel(b)}
            >
              {text(b)}
              {(b.kind === "island" || b.kind === "study") && b.movable && (
                <i
                  className="wk-grip"
                  onPointerDown={(e) => {
                    e.stopPropagation();
                    props.onDragStart(e, b, "resize");
                  }}
                />
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
