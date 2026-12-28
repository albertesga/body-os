// In-memory fake of the workshops of Aprender: the real sessions of the app, with an invented
// history. The rules the screens depend on are mirrored here.
import documentaries from "../../crates/learn/starter-pack/documentaries.json";
import packJson from "../../crates/learn/starter-pack/music-production.json";
import type { StudyBlock } from "../ipc/bindings/StudyBlock";
import type { FinishWorkshopInput } from "../ipc/bindings/FinishWorkshopInput";
import type { Documentary } from "../ipc/bindings/learn/Documentary";
import type { DomainPath } from "../ipc/bindings/learn/DomainPath";
import type { DomainToday } from "../ipc/bindings/learn/DomainToday";
import type { FocusEventInput } from "../ipc/bindings/learn/FocusEventInput";
import type { FocusSessionDetail } from "../ipc/bindings/learn/FocusSessionDetail";
import type { WorkshopEnd } from "../ipc/bindings/learn/WorkshopEnd";
import type { WorkshopRef } from "../ipc/bindings/learn/WorkshopRef";
import type { WorkshopRun } from "../ipc/bindings/learn/WorkshopRun";
import type { WorkshopSaveInput } from "../ipc/bindings/learn/WorkshopSaveInput";
import type { WorkshopView } from "../ipc/bindings/learn/WorkshopView";
import { TOOLS } from "./learnToolsFixtures";

export const MUSIC = { id: "core-music-production", name: "Producción musical", custom: false };
type Session = {
  key: string;
  order: number;
  title: string;
  era: string;
  description: string;
  workshop: { video: string; style: string; steps: string[]; result: string; alternative?: string };
  cards: { title: string; shortDefinition: string }[];
};
const SESSIONS = packJson.modules as unknown as Session[];
const FILMS = documentaries.items as unknown as Partial<Documentary>[];
const now = "2026-12-10T17:20:50.024Z";

/** `done`: how many sessions are done, from the first one. */
export function mockWorkshops(o: { done?: number; notes?: Record<string, string>; block: (id: number) => StudyBlock | undefined }) {
  const state = {
    done: new Set(SESSIONS.slice(0, o.done ?? 0).map((s) => s.key)),
    notes: { ...o.notes } as Record<string, string>,
    open: undefined as { key: string; run: WorkshopRun } | undefined,
  };
  const find = (key: string) => {
    const s = SESSIONS.find((x) => x.key === key);
    if (!s) throw { kind: "not_found", field: null, message: "Esta sesión de taller ya no existe." };
    return s;
  };
  const next = () => SESSIONS.find((s) => !state.done.has(s.key));
  const ref = (s?: Session): WorkshopRef | null => (s ? { moduleKey: s.key, title: s.title } : null);
  const film = (s: Session): Documentary | null => {
    const f = FILMS.find((d) => d.key === s.workshop.video);
    return f ? ({ by: null, year: null, episodes: null, filmaffinity: null, ...f, watch: { until: null, ...f.watch } } as Documentary) : null;
  };
  const view = (key: string | null): WorkshopView => {
    const s = find(key ?? state.open?.key ?? (next() ?? SESSIONS.at(-1)!).key);
    const video = film(s);
    const before = SESSIONS.filter((x) => x.order < s.order && x.era === s.era && state.notes[x.key]).at(-1);
    const { style, steps, result, alternative } = s.workshop;
    return {
      domainId: MUSIC.id, moduleKey: s.key, title: s.title, block: s.era, style, description: s.description, order: s.order, total: SESSIONS.length, steps, result, alternative: alternative ?? null, video,
      minutes: 60, videoMinutes: video?.minutes ?? 15, practiceMinutes: 55 - (video?.minutes ?? 15), done: state.done.has(s.key),
      previous: before ? { title: before.title, text: state.notes[before.key]! } : null,
      open: state.open?.key === s.key ? structuredClone(state.open.run) : null,
      otherOpen: state.open && state.open.key !== s.key ? ref(find(state.open.key)) : null,
    };
  };
  const path = (): DomainPath => ({
    domainId: MUSIC.id, name: MUSIC.name, completed: !next(),
    next: next() ? { key: next()!.key, title: next()!.title, rule: "workshop", reason: "Es la siguiente sesión del taller" } : null,
    modules: SESSIONS.map((s) => ({
      affinity: [], base: false, belowLevel: false, cardCount: s.cards.length, description: s.description, era: s.era, imported: state.done.has(s.key), key: s.key, level: null, order: s.order,
      pendingNew: 0, remembered: state.done.has(s.key) ? 2 : 0, statusCounts: {}, title: s.title, topicId: null, workshop: { style: s.workshop.style, done: state.done.has(s.key) },
    })) as DomainPath["modules"],
  });
  const today = (): DomainToday => {
    const s = next();
    const due = state.done.size > 0 ? 3 : 0;
    return {
      domainId: MUSIC.id, name: MUSIC.name, moduleKey: null, moduleTitle: null, addsCards: 0, cards: state.done.size * 3, known: state.done.size * 2,
      sizes: [5, 12, 20].map((minutes) => ({ minutes, reviews: due, newCards: 0 })),
      workshop: s ? { moduleKey: s.key, title: s.title, block: s.era } : null,
    };
  };
  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    learn_get_workshop: (a) => view(a.moduleKey as string | null),
    learn_start_workshop: (a) => {
      const s = find(a.moduleKey as string);
      const v = view(s.key);
      const stage = (position: number, key: string, plannedMinutes: number) => ({ position, stage: key, label: key, methodKey: null, methodLabel: null, plannedMinutes, activeSeconds: 0, state: position === 0 ? "current" : "pending" });
      const session = {
        ...TOOLS.focus, id: 900, domainId: MUSIC.id, domainName: MUSIC.name, objective: `Taller · ${s.title}`, plannedMinutes: 60, workshop: s.key, computedAt: now, currentPosition: 0,
        stages: [stage(0, "input", v.videoMinutes), stage(1, "application", v.practiceMinutes), stage(2, "reflection", 5)],
      } as unknown as FocusSessionDetail;
      state.open = { key: s.key, run: { session, steps: [], note: "" } };
      return structuredClone(state.open.run);
    },
    learn_save_workshop: (a) => {
      const { steps, note } = a.input as WorkshopSaveInput;
      Object.assign(state.open!.run, { steps, note });
      state.notes[state.open!.key] = note;
      return null;
    },
    learn_record_workshop: (a) => {
      const { kind, position } = a.input as FocusEventInput;
      const s = state.open!.run.session;
      Object.assign(s, kind === "pause" ? { status: "paused", running: false } : { status: "active", running: true });
      if (kind === "stage_complete" || kind === "stage_skip") {
        s.stages.find((x) => x.position === position)!.state = kind === "stage_complete" ? "done" : "skipped";
        const after = s.stages.find((x) => x.state === "pending");
        if (after) after.state = "current";
        s.currentPosition = after?.position ?? null;
      }
      return structuredClone(state.open!.run);
    },
    learn_finish_workshop: (a): WorkshopEnd => {
      const { block_id } = a.input as FinishWorkshopInput;
      const { key, run } = state.open!;
      const done = run.session.stages.some((x) => x.stage === "application" && x.state === "done");
      state.open = undefined;
      if (done) state.done.add(key);
      const block = block_id === null ? undefined : o.block(block_id);
      if (done && block) block.status = "done";
      return { done, minutes: 58, result: find(key).workshop.result, next: ref(next()) };
    },
  };
  const topic = (key: string) => {
    const s = SESSIONS.find((x) => x.key === key);
    return s && { domainName: MUSIC.name, cards: s.cards.map((c) => ({ title: c.title, definition: c.shortDefinition, itemId: null, known: false })), documentaries: [] };
  };
  return { state, handlers, path, today, topic };
}
