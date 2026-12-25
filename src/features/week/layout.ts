// Geometry of the week: which hours show, where each island goes and which slot is under
// the pointer. Pure functions; the rules about what may be saved live in Rust.
import { addDays } from "../../shared/dates";

export const STEP = 15;
export const DAY_END = 24 * 60;
export const MIN_DURATION = 15;
export const MAX_DURATION = 12 * 60;
/** Shortest study session, in minutes. */
export const MIN_STUDY = 5;
const DAY_START = 6 * 60;

/** Name of an event of another calendar that has none. */
export const UNTITLED = "Sin título";
export const externalBlock = (e: { key: string }) => `external-${e.key}`;

export type Block = { id: string; date: string; start_min: number; duration_min: number };
export type Placed<T> = T & { day: number; lane: number; lanes: number; overlaps: boolean };

export const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
export const snap = (min: number) => Math.round(min / STEP) * STEP;

/** First hour shown: 06:00, or earlier when an island needs it. */
export function firstMinute(blocks: Pick<Block, "start_min">[]): number {
  return Math.min(DAY_START, ...blocks.map((b) => Math.floor(b.start_min / 60) * 60));
}

/** Side-by-side lanes for the blocks of a week that share a moment. */
export function layOut<T extends Block>(blocks: T[], weekStart: string): Placed<T>[] {
  const out: Placed<T>[] = [];
  for (let day = 0; day < 7; day++) {
    const date = addDays(weekStart, day);
    const ofDay = blocks.filter((b) => b.date === date).sort((a, b) => a.start_min - b.start_min || b.duration_min - a.duration_min);
    let group: Placed<T>[] = [];
    let end = -1;
    const close = () => {
      const lanes = Math.max(0, ...group.map((g) => g.lane)) + 1;
      for (const g of group) {
        g.lanes = lanes;
        g.overlaps = group.some((o) => o !== g && o.start_min < g.start_min + g.duration_min && g.start_min < o.start_min + o.duration_min);
      }
      out.push(...group);
      group = [];
    };
    for (const b of ofDay) {
      if (b.start_min >= end) close();
      const taken = group.filter((g) => g.start_min + g.duration_min > b.start_min).map((g) => g.lane);
      let lane = 0;
      while (taken.includes(lane)) lane++;
      group.push({ ...b, day, lane, lanes: 1, overlaps: false });
      end = Math.max(end, b.start_min + b.duration_min);
    }
    close();
  }
  return out;
}

export type Area = Pick<DOMRect, "left" | "top" | "width" | "height">;

/** Day (0–6) and minute under a point of the seven-column area; null outside it. */
export function slotAt(x: number, y: number, area: Area, from: number): { day: number; min: number } | null {
  if (area.width <= 0 || area.height <= 0) return null;
  if (x < area.left || x >= area.left + area.width || y < area.top || y > area.top + area.height) return null;
  return {
    day: Math.floor(((x - area.left) / area.width) * 7),
    min: from + ((y - area.top) / area.height) * (DAY_END - from),
  };
}
