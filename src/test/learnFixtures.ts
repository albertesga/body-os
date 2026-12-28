// In-memory fake of the commands of Aprender. `learn/sample.json` holds real answers of the
// engine (the built-in topics, seed 7, invented history); the rules the screens depend on are
// mirrored here.
import documentariesJson from "../../crates/learn/starter-pack/documentaries.json";
import type { LearnState } from "../ipc/bindings/LearnState";
import type { ProposedStudy } from "../ipc/bindings/ProposedStudy";
import type { StudyBlock } from "../ipc/bindings/StudyBlock";
import type { StudyBlockInput } from "../ipc/bindings/StudyBlockInput";
import type { StudyStatus } from "../ipc/bindings/StudyStatus";
import type { WeekStudy } from "../ipc/bindings/WeekStudy";
import type { CardDetail } from "../ipc/bindings/learn/CardDetail";
import type { CardType } from "../ipc/bindings/learn/CardType";
import type { Catalog } from "../ipc/bindings/learn/Catalog";
import type { Documentary } from "../ipc/bindings/learn/Documentary";
import type { FormatStatus } from "../ipc/bindings/learn/FormatStatus";
import type { LessonRun } from "../ipc/bindings/learn/LessonRun";
import type { LessonSummary } from "../ipc/bindings/learn/LessonSummary";
import type { Progress } from "../ipc/bindings/learn/Progress";
import type { ReviewInput } from "../ipc/bindings/learn/ReviewInput";
import type { ReviewQueue } from "../ipc/bindings/learn/ReviewQueue";
import type { ReviewResult } from "../ipc/bindings/learn/ReviewResult";
import type { Round } from "../ipc/bindings/learn/Round";
import type { SaveCardInput } from "../ipc/bindings/learn/SaveCardInput";
import type { SearchHit } from "../ipc/bindings/learn/SearchHit";
import type { SearchQuery } from "../ipc/bindings/learn/SearchQuery";
import type { Settings } from "../ipc/bindings/learn/Settings";
import type { StarterPath } from "../ipc/bindings/learn/StarterPath";
import type { StudySettings } from "../ipc/bindings/learn/StudySettings";
import type { Today } from "../ipc/bindings/learn/Today";
import type { Topic } from "../ipc/bindings/learn/Topic";
import type { Verdict } from "../ipc/bindings/learn/Verdict";
import { addDays, parseIso } from "../shared/dates";
import { mockLearnTools } from "./learnToolsFixtures";
import { MUSIC, mockWorkshops } from "./workshopFixtures";
import sampleJson from "./learn/sample.json";

type Sample = {
  cards: CardDetail[];
  formats: FormatStatus[];
  hits: SearchHit[];
  lessons: LessonRun[];
  path: StarterPath;
  progress: Progress;
  queue: ReviewQueue;
  reviewSettings: Settings;
  rounds: Round[];
  today: { plan: Today };
  topics: Topic[];
  types: CardType[];
};
export const SAMPLE = sampleJson as unknown as Sample;
/** As the engine answers it: what a film does not say comes as `null`. */
export const FILMS: Documentary[] = (documentariesJson.items as unknown as Partial<Documentary>[]).map((d) => ({ by: null, year: null, minutes: null, episodes: null, watch: null, filmaffinity: null, ...d }) as Documentary);

const DOMAINS = [
  { id: "english", name: "Inglés", custom: false },
  { id: "history", name: "Historia", custom: false },
  { id: "rhetoric", name: "Retórica", custom: false },
  { id: "humor", name: "Humor", custom: false },
];
export const LEARN_NEEDS_SETUP: LearnState = { status: "needs_setup", message: null, adoptable: false, domains: DOMAINS, settings: null, session_minutes: 12 };
export const LEARN_READY: LearnState = {
  ...LEARN_NEEDS_SETUP,
  status: "ready",
  settings: { domains: DOMAINS.map((d) => d.id), englishLevel: "B1", dailyMinutes: 15, studyDays: [0, 1, 2, 3, 4], sessionMax: 45, timeSlot: null },
};
export const NO_STUDY: WeekStudy = { status: "off", blocks: [], session_max_min: 60 };

const invalid = (field: string, message: string) => ({ kind: "validation", field, message });
const plain = (t: string) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase().replace(/[^\p{L}\p{N} ]/gu, "").trim();
const SESSION_MAX = 60;

export type LearnOptions = {
  state?: Partial<LearnState>;
  today?: string;
  plan?: Partial<Today>;
  blocks?: (Partial<StudyBlock> & { date: string })[];
  /** Topics that are not in the library yet. */
  pending?: string[];
  /** Producción musical, with this many sessions done. */
  music?: number;
};

export function mockLearnState(o: LearnOptions = {}) {
  const today = o.today ?? "2026-12-10";
  const state = {
    learn: { ...LEARN_READY, ...o.state },
    blocks: [] as StudyBlock[],
    path: structuredClone(SAMPLE.path),
    topics: structuredClone(SAMPLE.topics),
    cards: structuredClone(SAMPLE.cards),
    hits: structuredClone(SAMPLE.hits),
    settings: { ...SAMPLE.reviewSettings },
    reviews: [] as ReviewInput[],
    nextId: 1000,
  };
  const music = o.music !== undefined;
  if (music) {
    state.learn.domains = [...state.learn.domains, MUSIC];
    if (state.learn.settings) state.learn.settings = { ...state.learn.settings, domains: [...state.learn.settings.domains, MUSIC.id] };
  }
  const nameOf = (id: string | null) => state.learn.domains.find((d) => d.id === id)?.name;
  const addBlock = (b: Partial<StudyBlock> & { date: string }) => {
    const row: StudyBlock = { domain_id: "english", start_min: null, duration_min: 15, status: "pending", title: "", ...b, id: b.id ?? state.nextId++ };
    row.title ||= nameOf(row.domain_id) ?? "Estudio";
    state.blocks.push(row);
    return row;
  };
  o.blocks?.forEach(addBlock);
  const modules = () => state.path.domains.flatMap((d) => d.modules);
  for (const m of modules()) if (o.pending?.includes(m.key)) Object.assign(m, { imported: false, remembered: 0, pendingNew: 0, statusCounts: {} });

  const save = (input: StudySettings) => {
    if (input.domains.length === 0) throw invalid("domains", "Elige al menos un tema.");
    state.learn = { ...state.learn, status: "ready", adoptable: false, settings: { ...input } };
    return state.learn;
  };
  const cardOf = (id: number) => {
    const c = state.cards.find((x) => x.card.id === id);
    if (!c) throw { kind: "not_found", field: null, message: "Esta tarjeta ya no existe." };
    return c;
  };
  const sync = (c: CardDetail) => {
    const { card: k } = c;
    const hit: SearchHit = {
      snippet: null, id: k.id, uid: k.uid, title: k.content.title, shortDefinition: k.content.shortDefinition, domainId: k.content.domainId, cardTypeId: k.cardType.id,
      cardTypeLabel: k.cardType.label, status: k.status, isFavorite: k.isFavorite, nextReviewAt: c.nextReviewAt, createdAt: k.createdAt, updatedAt: k.updatedAt, archivedAt: k.archivedAt,
    };
    state.hits = [...state.hits.filter((h) => h.id !== k.id), hit].sort((a, b) => a.title.localeCompare(b.title, "es"));
    return structuredClone(c);
  };
  const weekStudy = (monday: string): WeekStudy =>
    state.learn.status === "ready"
      ? {
          status: "ready",
          session_max_min: SESSION_MAX,
          blocks: state.blocks.filter((b) => b.status !== "removed" && b.date >= monday && b.date <= addDays(monday, 6)).sort((a, b) => a.date.localeCompare(b.date) || (a.start_min ?? 1440) - (b.start_min ?? 1440)),
        }
      : { ...NO_STUDY, status: state.learn.status === "unavailable" ? "failed" : "off" };

  const workshops = mockWorkshops({ done: o.music, block: (id) => state.blocks.find((b) => b.id === id) });
  const tools = mockLearnTools({ today, nextId: () => state.nextId++, card: cardOf, titleOf: (id) => state.hits.find((h) => h.id === id)?.title ?? "" });
  const types = () => [...SAMPLE.types, ...tools.state.types];
  const own: Record<string, (a: Record<string, unknown>) => unknown> = {
    learn_get_state: () => ({ ...state.learn }),
    learn_get_open_focus: (a) => (workshops.state.open ? structuredClone(workshops.state.open.run.session) : tools.handlers.learn_get_open_focus!(a)),
    learn_adopt_data: () => save(LEARN_READY.settings!),
    learn_complete_setup: (a) => save(a.input as StudySettings),
    learn_save_profile: (a) => save(a.input as StudySettings),
    learn_create_domain: (a) => {
      const name = a.name as string;
      if (state.learn.domains.some((d) => plain(d.name) === plain(name))) throw invalid("name", "Ya hay un tema con ese nombre.");
      state.learn = { ...state.learn, domains: [...state.learn.domains, { id: plain(name).replaceAll(" ", "-"), name, custom: true }] };
      return state.learn;
    },
    learn_get_review_settings: () => state.settings,
    learn_save_review_settings: (a) => {
      const s = a.input as Settings;
      if (s.maxReviewsPerDay < 1 || s.maxReviewsPerDay > 1000) throw invalid("maxReviewsPerDay", "El límite de repasos debe estar entre 1 y 1000.");
      return (state.settings = { ...s });
    },
    learn_get_path: () => ({ ...structuredClone(state.path), domains: [...structuredClone(state.path.domains), ...(music ? [workshops.path()] : [])] }),
    learn_get_topic: (a) => {
      const session = workshops.topic(a.moduleKey as string);
      if (session) return { ...session, ...workshops.path().modules.find((x) => x.key === a.moduleKey) };
      const t = state.topics.find((x) => x.key === a.moduleKey);
      const m = modules().find((x) => x.key === a.moduleKey);
      if (!m || !t) throw { kind: "not_found", field: null, message: "Este tema ya no existe." };
      return { ...t, ...m, documentaries: FILMS.filter((f) => f.modules.includes(m.key)) };
    },
    learn_add_topic: (a) => {
      const m = modules().find((x) => x.key === a.moduleKey)!;
      const created = m.imported ? 0 : m.cardCount;
      Object.assign(m, { imported: true, pendingNew: m.cardCount });
      return { created, linked: 0 };
    },
    learn_add_all_topics: () => {
      let created = 0;
      for (const m of modules()) {
        if (m.imported) continue;
        created += m.cardCount;
        Object.assign(m, { imported: true, pendingNew: m.cardCount });
      }
      return { created, linked: 0 };
    },
    learn_get_today: () => {
      const plan = { ...SAMPLE.today.plan, ...o.plan };
      const { blocks } = weekStudy(today);
      const todays = blocks.filter((b) => b.date === today);
      // A planned length says what it brings too; here, what the usual one brings.
      const domains = [...plan.domains, ...(music ? [workshops.today()] : [])].map((d) => {
        const planned = todays.filter((b) => b.domain_id === d.domainId && !d.sizes.some((s) => s.minutes === b.duration_min));
        return { ...d, sizes: [...d.sizes, ...planned.map((b) => ({ ...d.sizes[1]!, minutes: Math.min(60, b.duration_min) }))] };
      });
      return { plan: { ...plan, domains }, blocks: todays };
    },
    learn_start_session: (a) => {
      const input = a.input as { domainId: string; minutes: number };
      const run = SAMPLE.lessons.find((l) => l.domainId === input.domainId) ?? SAMPLE.lessons[0]!;
      return { ...run, minutes: input.minutes };
    },
    learn_finish_session: (a): LessonSummary => {
      const input = a.input as { block_id: number | null; completed: boolean };
      const block = state.blocks.find((b) => b.id === input.block_id);
      if (block && input.completed) block.status = "done";
      const rated = state.reviews.length;
      return {
        minutes: 12, asked: rated, recalled: state.reviews.filter((r) => r.rating === 3).length, newAsked: 0, newRecalled: 0, newCards: ["Excuse me", "No worries"],
        nextReview: { title: "Nice to meet you", dueAt: "2026-12-13T08:00:00Z" }, goal: null,
      };
    },
    learn_check_answer: (a): Verdict => {
      const given = plain(a.given as string);
      const all = (a.accepted as string[]).map(plain);
      if (all.includes(given)) return "correct";
      return all.some((x) => x.length > 4 && x.length === given.length && [...x].filter((c, i) => c !== given[i]).length === 1) ? "typo" : "wrong";
    },
    learn_record_review: (a): ReviewResult => {
      const r = a.input as ReviewInput;
      state.reviews.push(r);
      return { reviewId: state.reviews.length, rating: r.rating, outcome: r.rating > 1 ? "success" : "fail", phase: "review", nextDueAt: "2026-12-13T08:00:00Z", intervalDays: 3, intervalLabel: "3 días" };
    },
    learn_correct_review: (a): ReviewResult => {
      const row = state.reviews[(a.reviewId as number) - 1]!;
      row.rating = a.rating as number;
      return { reviewId: a.reviewId as number, rating: row.rating, outcome: row.rating > 1 ? "success" : "fail", phase: "review", nextDueAt: "2026-12-13T08:00:00Z", intervalDays: 3, intervalLabel: "3 días" };
    },
    learn_record_practice: () => state.nextId++,
    learn_list_formats: () => SAMPLE.formats,
    learn_compose_round: (a) => {
      const i = a.input as { format: string; domainId: string };
      return structuredClone(SAMPLE.rounds.find((r) => r.format === i.format && r.domainId === i.domainId) ?? { ...i, steps: [] });
    },
    learn_get_review_queue: () => structuredClone(SAMPLE.queue),
    learn_postpone_reviews: () => ({ postponed: SAMPLE.queue.dueTotal, until: addDays(today, 1) }),
    learn_search_cards: (a) => {
      const q = a.query as SearchQuery;
      const text = q.text ? plain(q.text) : "";
      const found = state.hits.filter(
        (h) =>
          (q.onlyArchived ? !!h.archivedAt : q.includeArchived || !h.archivedAt) &&
          (!text || plain(`${h.title} ${h.shortDefinition}`).includes(text)) &&
          (q.domainIds.length === 0 || q.domainIds.includes(h.domainId)) &&
          (q.statuses.length === 0 || q.statuses.includes(h.status)) &&
          (!q.favoritesOnly || h.isFavorite) &&
          (q.own === null || q.own === !h.uid.startsWith("starter-")) &&
          (q.topicId === null || state.cards.some((c) => c.card.id === h.id && c.card.content.topicIds.includes(q.topicId!))),
      );
      const from = q.offset ?? 0;
      return { total: found.length, items: found.slice(from, from + (q.limit ?? 50)) };
    },
    learn_get_card: (a) => structuredClone(cardOf(a.id as number)),
    learn_list_card_types: () => types(),
    learn_save_card: (a) => {
      const { id, expectedVersion, content, origin } = a.input as SaveCardInput;
      if (!content.title.trim()) throw invalid("title", "Escribe un título.");
      const now = `${today}T10:00:00Z`;
      if (id === null) {
        const base = structuredClone(SAMPLE.cards[0]!);
        const cardType = types().find((t) => t.id === content.cardTypeId)!;
        const card = { ...base.card, id: state.nextId++, uid: "own", content, cardType, status: "captured" as const, evidence: [], citations: [], createdAt: now, updatedAt: now, currentVersion: 1 };
        const made: CardDetail = { ...base, card, reviews: 0, nextReviewAt: null, versions: [{ versionNo: 1, changeKind: "create", createdAt: now }], milestones: base.milestones.map((m) => ({ ...m, reached: false })) };
        state.cards.push(made);
        tools.cardMade(origin, made);
        return sync(made);
      }
      const c = cardOf(id);
      if (c.card.currentVersion !== expectedVersion) throw { kind: "stale", field: null, message: "Esta tarjeta ha cambiado mientras la editabas." };
      const versionNo = c.card.currentVersion + 1;
      Object.assign(c.card, { content, currentVersion: versionNo, updatedAt: now });
      c.versions = [{ versionNo, changeKind: "update", createdAt: now }, ...c.versions];
      return sync(c);
    },
    learn_restore_card_version: (a) => {
      const c = cardOf(a.id as number);
      const versionNo = c.card.currentVersion + 1;
      const original = SAMPLE.cards.find((x) => x.card.id === a.id);
      if (original) c.card.content = structuredClone(original.card.content);
      c.card.currentVersion = versionNo;
      c.versions = [{ versionNo, changeKind: "restore", createdAt: `${today}T11:00:00Z` }, ...c.versions];
      return sync(c);
    },
    learn_set_card_archived: (a) => {
      const c = cardOf(a.id as number);
      c.card.archivedAt = a.archived ? `${today}T10:00:00Z` : null;
      return sync(c);
    },
    learn_set_card_favorite: (a) => {
      const c = cardOf(a.id as number);
      c.card.isFavorite = a.favorite as boolean;
      sync(c);
      return state.hits.find((h) => h.id === a.id);
    },
    learn_list_documentaries: (): Catalog => ({ format: documentariesJson.format, version: documentariesJson.version, checkedOn: documentariesJson.checkedOn, items: FILMS }),
    // The player page only exists in the app.
    learn_get_documentary_player: () => "about:blank",
    learn_open_documentary_page: () => null,
    learn_get_progress: () => SAMPLE.progress,
    learn_delete_data: (a) => {
      const left = tools.handlers.learn_delete_data!(a);
      state.learn = { ...LEARN_NEEDS_SETUP };
      return left;
    },
    learn_propose_week: (a) => {
      const monday = addDays(a.date as string, -((parseIso(a.date as string).getDay() + 6) % 7));
      const from = a.today as string;
      const { blocks } = weekStudy(monday);
      const placed: ProposedStudy[] = blocks.filter((b) => b.start_min === null && b.status === "pending" && b.date >= from).map((b) => ({ id: b.id, domain_id: b.domain_id, title: b.title, date: b.date, start_min: 1140, duration_min: b.duration_min }));
      for (const [n, d] of (state.learn.settings?.studyDays ?? []).entries()) {
        const date = addDays(monday, d);
        if (date < from || blocks.some((b) => b.date === date)) continue;
        const domain_id = state.learn.settings!.domains[n % state.learn.settings!.domains.length]!;
        placed.push({ id: null, domain_id, title: nameOf(domain_id)!, date, start_min: 1140, duration_min: state.learn.settings!.dailyMinutes });
      }
      return { placed: placed.sort((x, y) => x.date.localeCompare(y.date)), full_days: [] };
    },
    learn_save_block: (a) => {
      const input = a.input as StudyBlockInput;
      const longest = input.domain_id === MUSIC.id ? 60 : SESSION_MAX;
      if (input.duration_min < 5 || input.duration_min > longest) throw invalid("duration_min", `La sesión debe durar entre 5 y ${SESSION_MAX} minutos.`);
      const row = state.blocks.find((b) => b.id === input.id) ?? addBlock({ domain_id: input.domain_id, date: input.date });
      const { date, start_min, duration_min } = input;
      return { ...Object.assign(row, { date, start_min, duration_min }) };
    },
    learn_set_block_status: (a) => ({ ...Object.assign(state.blocks.find((b) => b.id === a.id)!, { status: a.status as StudyStatus }) }),
  };
  return { state, tools: tools.state, workshops: workshops.state, handlers: { ...tools.handlers, ...workshops.handlers, ...own }, weekStudy };
}
export type LearnBackend = ReturnType<typeof mockLearnState>;
