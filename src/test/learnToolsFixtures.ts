// In-memory fake of the tools of Aprender: notes, sources, videos, sessions of the user, map,
// goals, reports and data. `learn/tools.json` holds real answers of the engine over an invented
// history; its cards share ids with the ones of `sample.json`. Only the rules the screens
// depend on are mirrored here.
import type { AttemptInput } from "../ipc/bindings/learn/AttemptInput";
import type { AttemptResult } from "../ipc/bindings/learn/AttemptResult";
import type { Candidate } from "../ipc/bindings/learn/Candidate";
import type { Capture } from "../ipc/bindings/learn/Capture";
import type { CaptureCard } from "../ipc/bindings/learn/CaptureCard";
import type { CaptureDetail } from "../ipc/bindings/learn/CaptureDetail";
import type { CaptureInput } from "../ipc/bindings/learn/CaptureInput";
import type { CaptureMove } from "../ipc/bindings/learn/CaptureMove";
import type { CardDecision } from "../ipc/bindings/learn/CardDecision";
import type { CardDetail } from "../ipc/bindings/learn/CardDetail";
import type { CardOrigin } from "../ipc/bindings/learn/CardOrigin";
import type { CardType } from "../ipc/bindings/learn/CardType";
import type { CardTypeInput } from "../ipc/bindings/learn/CardTypeInput";
import type { DataStatus } from "../ipc/bindings/learn/DataStatus";
import type { DomainAnalytics } from "../ipc/bindings/learn/DomainAnalytics";
import type { DomainRegistry } from "../ipc/bindings/learn/DomainRegistry";
import type { EvidenceReference } from "../ipc/bindings/learn/EvidenceReference";
import type { ExerciseFeedback } from "../ipc/bindings/learn/ExerciseFeedback";
import type { FocusCompleteInput } from "../ipc/bindings/learn/FocusCompleteInput";
import type { FocusEventInput } from "../ipc/bindings/learn/FocusEventInput";
import type { FocusPreviewStage } from "../ipc/bindings/learn/FocusPreviewStage";
import type { FocusScopeItems } from "../ipc/bindings/learn/FocusScopeItems";
import type { FocusSessionDetail } from "../ipc/bindings/learn/FocusSessionDetail";
import type { FocusSessionSummary } from "../ipc/bindings/learn/FocusSessionSummary";
import type { FocusSetup } from "../ipc/bindings/learn/FocusSetup";
import type { FocusStartInput } from "../ipc/bindings/learn/FocusStartInput";
import type { FollowUpQuestions } from "../ipc/bindings/learn/FollowUpQuestions";
import type { GeneratedExercise } from "../ipc/bindings/learn/GeneratedExercise";
import type { GoalInput } from "../ipc/bindings/learn/GoalInput";
import type { Goals } from "../ipc/bindings/learn/Goals";
import type { GoalStatus } from "../ipc/bindings/learn/GoalStatus";
import type { Graph } from "../ipc/bindings/learn/Graph";
import type { GraphFilter } from "../ipc/bindings/learn/GraphFilter";
import type { GraphLinkInput } from "../ipc/bindings/learn/GraphLinkInput";
import type { GroupInput } from "../ipc/bindings/learn/GroupInput";
import type { ImportChoice } from "../ipc/bindings/learn/ImportChoice";
import type { Inbox } from "../ipc/bindings/learn/Inbox";
import type { InboxView } from "../ipc/bindings/learn/InboxView";
import type { ItemInput } from "../ipc/bindings/learn/ItemInput";
import type { MethodView } from "../ipc/bindings/learn/MethodView";
import type { MilestoneInput } from "../ipc/bindings/learn/MilestoneInput";
import type { Organization } from "../ipc/bindings/learn/Organization";
import type { PausePrompt } from "../ipc/bindings/learn/PausePrompt";
import type { PlanStatus } from "../ipc/bindings/learn/PlanStatus";
import type { PortfolioEntry } from "../ipc/bindings/learn/PortfolioEntry";
import type { PracticePlans } from "../ipc/bindings/learn/PracticePlans";
import type { PromptInput } from "../ipc/bindings/learn/PromptInput";
import type { Recommendations } from "../ipc/bindings/learn/Recommendations";
import type { ReportSummary } from "../ipc/bindings/learn/ReportSummary";
import type { RetrievalPrompt } from "../ipc/bindings/learn/RetrievalPrompt";
import type { SaveSourceInput } from "../ipc/bindings/learn/SaveSourceInput";
import type { SkillPlanInput } from "../ipc/bindings/learn/SkillPlanInput";
import type { SourceFilter } from "../ipc/bindings/learn/SourceFilter";
import type { SourceSheet } from "../ipc/bindings/learn/SourceSheet";
import type { SourceSummary } from "../ipc/bindings/learn/SourceSummary";
import type { StoredReport } from "../ipc/bindings/learn/StoredReport";
import type { TimelineEvent } from "../ipc/bindings/learn/TimelineEvent";
import type { VideoConsolidation } from "../ipc/bindings/learn/VideoConsolidation";
import type { VideoNote } from "../ipc/bindings/learn/VideoNote";
import type { VideoNoteInput } from "../ipc/bindings/learn/VideoNoteInput";
import type { VideoSession } from "../ipc/bindings/learn/VideoSession";
import type { VideoSetup } from "../ipc/bindings/learn/VideoSetup";
import type { VideoStartInput } from "../ipc/bindings/learn/VideoStartInput";
import toolsJson from "./learn/tools.json";

type Tools = {
  captures: CaptureDetail[];
  close: VideoConsolidation;
  compare: Record<string, DomainAnalytics>;
  coreMethods: MethodView[];
  dataStatus: DataStatus;
  exercises: { domainId: string; methodKey: string; exercise: GeneratedExercise; feedback: ExerciseFeedback | null }[];
  focus: FocusSessionDetail;
  focusCards: FocusScopeItems;
  focusPreview: FocusPreviewStage[];
  focusSetup: Record<string, FocusSetup>;
  followUp: FollowUpQuestions;
  followedClose: VideoConsolidation;
  goals: Goals;
  map: Graph;
  methods: Record<string, Omit<DomainRegistry, "coreMethods" | "references">>;
  organization: Organization;
  pause: PausePrompt;
  plans: PracticePlans;
  portfolio: Record<string, PortfolioEntry[]>;
  prepared: ItemInput;
  questions: RetrievalPrompt[];
  references: EvidenceReference[];
  reportList: ReportSummary[];
  reports: StoredReport[];
  results: AttemptResult[];
  sessions: FocusSessionSummary[];
  sheets: SourceSheet[];
  suggestions: Recommendations;
  suggestionsAll: Recommendations;
  timeline: TimelineEvent[];
  used: CardDetail;
  video: VideoSession;
  videoSetup: Record<string, VideoSetup>;
};
export const TOOLS = toolsJson as unknown as Tools;

/** The dialogs of the system are not in the answers of the engine. */
export const IMPORT: ImportChoice = {
  choice: 1,
  preview: {
    previewId: "p1",
    fileName: "tarjetas.md",
    format: "markdown",
    cards: [
      { index: 0, position: "línea 1", title: "Break the ice", domainId: "english", cardTypeLabel: "Expresión", newCardType: false, status: "captured", declaredStatus: null, duplicate: null, defaultDecision: "create", warnings: [], evidenceCount: 0, applicationCount: 0 },
      {
        index: 1, position: "línea 9", title: "Do", domainId: "english", cardTypeLabel: "Palabra", newCardType: false, status: "captured", declaredStatus: null, defaultDecision: "skip", warnings: [], evidenceCount: 0, applicationCount: 0,
        duplicate: { kind: "exact", itemId: 33, title: "do", position: null },
      },
    ],
    errors: [{ position: "línea 14", message: "El tipo «Modismo» no existe" }],
    warnings: [],
  },
};

const invalid = (field: string, message: string) => ({ kind: "validation", field, message });
const gone = () => ({ kind: "not_found", field: null, message: "Ya no existe." });
const web = (url: string) => /^https?:\/\//.test(url);
const secondsOf = (at: string) => {
  const m = /^(?:(\d+):)?(\d+):([0-5]\d)$/.exec(at.trim());
  if (!m) throw invalid("timestamp", "Formato no válido: usa MM:SS o HH:MM:SS");
  return Number(m[1] ?? 0) * 3600 + Number(m[2]) * 60 + Number(m[3]);
};

/** What the fake needs from the rest of the module. */
type Rest = {
  today: string;
  nextId: () => number;
  card: (id: number) => CardDetail;
  titleOf: (id: number) => string;
};

export function mockLearnTools(rest: Rest) {
  const { today, nextId } = rest;
  const now = `${today}T12:20:00.000Z`;
  const copy = structuredClone;
  const T = copy(TOOLS);
  const state = {
    notes: T.captures,
    sheets: T.sheets,
    /** Video being watched, or left halfway. */
    video: null as VideoSession | null,
    close: T.close,
    followUps: [] as { id: number }[],
    toVerify: [] as VideoNote[],
    focus: null as FocusSessionDetail | null,
    sessions: T.sessions,
    plans: T.plans,
    organization: T.organization,
    questions: T.questions,
    map: T.map,
    goals: T.goals.goals,
    putOff: [] as string[],
    reports: [...T.reports],
    timeline: T.timeline,
    data: T.dataStatus,
    /** The kinds of card of the user. */
    types: [] as CardType[],
  };

  const note = (id: unknown) => {
    const n = state.notes.find((x) => x.capture.id === id);
    if (!n) throw gone();
    return n;
  };
  const inbox = (view: InboxView): Inbox => {
    const of = (v: string) => state.notes.filter((n) => n.capture.status === v).map((n) => n.capture);
    const items = of(view);
    const twins = items.filter((n) => n.url && items.some((m) => m.id !== n.id && m.url === n.url)).map((n) => n.id);
    return copy({ items, counts: { pending: of("pending").length, postponed: of("postponed").length, processed: of("processed").length, archived: of("archived").length }, repeated: twins.length > 1 ? [twins] : [] });
  };
  const sheet = (id: unknown) => {
    const s = state.sheets.find((x) => x.detail.source.id === id);
    if (!s) throw gone();
    return s;
  };
  const summary = ({ detail: d }: SourceSheet): SourceSummary => ({
    ...d.source,
    cardCount: d.linkedItems.length,
    excerptCount: d.excerpts.filter((x) => !x.archivedAt).length,
    timestampCount: d.timestamps.filter((x) => !x.archivedAt).length,
    attachmentCount: d.attachments.length,
  });
  const proposal = (id: unknown): Candidate => [...state.sheets.flatMap((s) => s.proposals), ...state.close.candidates].find((p) => p.id === id)!;
  const video = () => {
    if (!state.video) throw gone();
    return copy(state.video);
  };
  const focus = () => {
    if (!state.focus) throw gone();
    return copy(state.focus);
  };
  const goals = (): Goals => {
    const underWay = (title: string) => state.goals.find((g) => g.title === title && (g.status === "active" || g.status === "paused"));
    return copy({ goals: state.goals, templates: T.goals.templates.map((t) => ({ ...t, activeGoalId: underWay(t.title)?.id ?? null })) });
  };
  const goal = (id: unknown) => state.goals.find((g) => g.id === id)!;
  const sameNode = (a: { kind: string; id: number }, b: { kind: string; id: number }) => a.kind === b.kind && a.id === b.id;

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    // Notes.
    learn_prepare_card: (a): ItemInput => {
      const from = a.origin as CardOrigin;
      const domainId = a.domainId as string | null;
      const cardTypeId = a.cardTypeId as number | null;
      const base = { ...TOOLS.prepared, domainId: domainId ?? TOOLS.prepared.domainId, cardTypeId: cardTypeId ?? TOOLS.prepared.cardTypeId };
      return from.from === "capture" ? { ...base, title: note(from.id).capture.title || note(from.id).capture.content } : { ...base, title: proposal(from.id).title, shortDefinition: proposal(from.id).body };
    },
    learn_save_capture: (a): Capture => {
      const input = a.input as CaptureInput;
      if (!input.content.trim() && !input.url.trim()) throw invalid("content", "Escribe qué quieres apuntar");
      if (input.url.trim() && !web(input.url)) throw invalid("url", "Solo se admiten enlaces web (http o https)");
      const { timestamp, ...fields } = input;
      const seconds = timestamp ? secondsOf(timestamp) : null;
      const old = a.id === null ? undefined : note(a.id);
      const n = old ?? { ...copy(TOOLS.captures[0]!), cards: [], duplicateIds: [] };
      n.capture = { ...n.capture, ...fields, timestampDisplay: timestamp, timestampSeconds: seconds, updatedAt: now, ...(old ? {} : { id: nextId(), uid: "new", createdAt: now, status: "pending", cardCount: 0 }) };
      if (!old) state.notes.unshift(n);
      return { ...n.capture };
    },
    learn_list_captures: (a) => inbox(a.view as InboxView),
    learn_count_captures: () => inbox("pending").counts,
    learn_get_capture: (a) => copy(note(a.id)),
    learn_move_capture: (a) => {
      const change = a.change as CaptureMove;
      const c = note(a.id).capture;
      c.postponedUntil = change.to === "later" ? change.until : null;
      c.status = change.to === "later" ? "postponed" : change.to === "archived" ? "archived" : c.cardCount > 0 ? "processed" : "pending";
      return { ...c };
    },
    learn_delete_capture: (a) => {
      if (note(a.id).capture.cardCount > 0) throw invalid("id", "De este apunte ya salió una tarjeta: puedes archivarlo");
      state.notes = state.notes.filter((n) => n.capture.id !== a.id);
      return null;
    },
    learn_merge_captures: (a) => {
      const others = a.otherIds as number[];
      const main = note(a.id);
      main.capture.notes = [main.capture.notes, ...others.map((id) => note(id).capture.content)].filter(Boolean).join("\n");
      for (const id of others) note(id).capture.status = "merged";
      return copy(main);
    },
    learn_make_source_from_capture: (a) => {
      const c = note(a.id).capture;
      const made = handlers.learn_save_source!({ input: { id: null, video: null, content: { ...TOOLS.sheets[2]!.detail.source, title: c.title || c.content, url: c.url, kind: "other" } } }) as SourceSheet;
      Object.assign(c, { sourceId: made.detail.source.id, sourceTitle: made.detail.source.title });
      return copy(note(a.id));
    },

    // Sources.
    learn_list_sources: (a) => {
      const f = a.filter as SourceFilter;
      if (f.scope === "bundled") return [];
      const text = f.query?.toLowerCase() ?? "";
      return state.sheets.map(summary).filter((s) => (f.includeArchived || !s.archivedAt) && (!f.kind || s.kind === f.kind) && `${s.title} ${s.author}`.toLowerCase().includes(text));
    },
    learn_get_source: (a) => copy(sheet(a.id)),
    learn_save_source: (a) => {
      const { id, content, video: v } = a.input as SaveSourceInput;
      if (!content.title.trim()) throw invalid("title", "Escribe un título");
      if (content.url && !web(content.url)) throw invalid("url", "Solo se admiten enlaces web (http o https)");
      const s = id === null ? (copy(TOOLS.sheets[content.kind === "video" ? 1 : 2]!)) : sheet(id);
      if (id === null) {
        Object.assign(s, { proposals: [], sessions: [], transcripts: [] });
        Object.assign(s.detail, { excerpts: [], timestamps: [], attachments: [], linkedItems: [] });
        s.detail.source.id = nextId();
        state.sheets.push(s);
      }
      Object.assign(s.detail.source, content);
      if (s.player && v) {
        const file = v.place.at === "chosen" ? "charla.mp4" : s.player.video.fileName;
        s.player.source = s.detail.source;
        s.player.youtubeId = v.place.at === "web" && content.url.includes("youtube.com") ? "abcdefghijk" : null;
        s.player.video = { ...s.player.video, videoKind: v.kind, durationDisplay: v.duration, language: v.language, location: v.place.at === "web" ? "web" : "local", fileName: v.place.at === "web" ? null : file, fileExists: v.place.at === "web" ? null : true };
      }
      return copy(s);
    },
    learn_set_source_archived: (a) => {
      sheet(a.id).detail.source.archivedAt = a.archived ? now : null;
      return copy(sheet(a.id));
    },
    learn_add_source_quote: (a) => {
      const input = a.input as { text: string; chapter: string; page: string; notes: string };
      if (!input.text.trim()) throw invalid("text", "Escribe la cita");
      sheet(a.sourceId).detail.excerpts.push({ ...input, id: nextId(), createdAt: now, archivedAt: null, startSeconds: null, endSeconds: null, attachmentId: null });
      return copy(sheet(a.sourceId));
    },
    learn_add_source_mark: (a) => {
      const input = a.input as { sourceId: number; at: string; label: string; notes: string };
      const seconds = secondsOf(input.at);
      const { timestamps } = sheet(input.sourceId).detail;
      timestamps.push({ id: nextId(), seconds, display: input.at, label: input.label, notes: input.notes, createdAt: now, archivedAt: null });
      timestamps.sort((x, y) => x.seconds - y.seconds);
      return copy(sheet(input.sourceId));
    },
    learn_add_source_text: (a) => {
      const input = a.input as { kind: "notes"; title: string; body: string; origin: "user_provided"; originUrl: string };
      sheet(a.sourceId).detail.attachments.push({ ...input, id: nextId(), createdAt: now, archivedAt: null });
      return copy(sheet(a.sourceId));
    },
    learn_set_source_part_archived: (a) => {
      const s = state.sheets.find(({ detail: d }) => (a.part === "excerpt" ? d.excerpts : a.part === "timestamp" ? d.timestamps : d.attachments).some((x) => x.id === a.id))!;
      const d = s.detail;
      const part = (a.part === "excerpt" ? d.excerpts : a.part === "timestamp" ? d.timestamps : d.attachments).find((x) => x.id === a.id)!;
      part.archivedAt = a.archived ? now : null;
      return copy(s);
    },
    learn_add_transcript: (a) => {
      const input = a.input as { title: string; body: string };
      if (!input.body.trim()) throw invalid("body", "Pega la transcripción");
      const s = sheet(a.sourceId);
      s.transcripts = copy(TOOLS.sheets[1]!.transcripts);
      return copy(s);
    },
    learn_pick_transcript: (a) => handlers.learn_add_transcript!({ sourceId: a.sourceId, input: { title: "", body: "x" } }),
    learn_quote_transcript: (a) => {
      const s = sheet(a.sourceId);
      const t = s.transcripts.find((x) => x.attachmentId === a.attachmentId)!;
      const said = t.segments.filter((x) => (a.ordinals as number[]).includes(x.ordinal));
      const text = said.map((x) => x.text).join(" ");
      s.detail.excerpts.push({ id: nextId(), text, chapter: "", page: "", notes: "", createdAt: now, archivedAt: null, startSeconds: said[0]!.startSeconds, endSeconds: null, attachmentId: t.attachmentId });
      return copy(s);
    },
    learn_propose_cards: (a) => {
      const s = sheet(a.sourceId);
      for (const title of s.detail.source.mainConcepts)
        if (!s.proposals.some((p) => p.title === title)) s.proposals.push({ ...TOOLS.sheets[0]!.proposals[0]!, id: nextId(), sourceId: a.sourceId as number, title, body: "", status: "pending" });
      return copy(s);
    },
    learn_add_proposal: (a) => {
      const input = a.input as { sourceId: number; title: string };
      sheet(input.sourceId).proposals.push({ ...TOOLS.sheets[0]!.proposals[0]!, id: nextId(), sourceId: input.sourceId, title: input.title, body: "" });
      return copy(sheet(input.sourceId));
    },
    learn_set_proposal_rejected: (a) => ({ ...Object.assign(proposal(a.id), { status: a.rejected ? "rejected" : "pending" }) }),
    learn_link_source: (a) => {
      const { sourceId, itemId, page } = a.input as { sourceId: number; itemId: number; page: string };
      const c = rest.card(itemId).card;
      sheet(sourceId).detail.linkedItems.push({ citationId: nextId(), itemId, title: c.content.title, domainId: c.content.domainId, cardTypeLabel: c.cardType.label, excerptId: null, timestampId: null, page, timestampSeconds: null, createdAt: now, removedAt: null });
      return copy(sheet(sourceId));
    },
    learn_open_source: () => null,

    // Videos.
    learn_pick_video: () => ({ choice: 1, name: "charla.mp4" }),
    learn_get_video_address: (a) => ({ from: sheet(a.sourceId).player?.youtubeId ? "youtube" : "file", url: "about:blank" }),
    learn_get_video_setup: (a) => TOOLS.videoSetup[a.domainId as string] ?? TOOLS.videoSetup.english,
    learn_get_videos_pending: () => ({ open: state.video?.endedAt === null ? state.video : null, followUps: state.followUps, toVerify: state.toVerify.map((n) => ({ note: n, sourceTitle: "The history of English" })) }),
    learn_start_video: (a) => {
      const input = a.input as VideoStartInput;
      const every = input.pauseIntervalMinutes;
      state.video = { ...(copy(TOOLS.video)), ...input, id: nextId(), sourceTitle: sheet(input.sourceId).detail.source.title, notes: [], activities: [], positionSeconds: 0, nextPauseAt: every ? every * 60 : null };
      return video();
    },
    learn_get_video_session: video,
    learn_record_video_event: (a) => {
      const v = state.video!;
      v.running = a.kind === "resume";
      if (a.position !== null) v.positionSeconds = a.position as number;
      return video();
    },
    learn_touch_video: (a) => {
      state.video!.positionSeconds = a.position as number;
      return null;
    },
    learn_set_video_pauses: (a) => {
      const every = a.intervalMinutes as number | null;
      Object.assign(state.video!, { pauseIntervalMinutes: every, nextPauseAt: every ? (a.position as number) + every * 60 : null });
      return video();
    },
    learn_get_video_pause: (a) => (state.video!.nextPauseAt !== null && (a.position as number) >= state.video!.nextPauseAt ? { ...TOOLS.pause, position: a.position } : null),
    learn_resolve_video_pause: (a) => {
      state.video!.nextPauseAt = (a.position as number) + (a.action === "snooze" ? 60 : (state.video!.pauseIntervalMinutes ?? 5) * 60);
      return video();
    },
    learn_add_video_note: (a) => {
      const input = a.input as VideoNoteInput;
      state.video!.notes.push({ id: nextId(), sessionId: state.video!.id, seconds: secondsOf(input.at), display: input.at, kind: input.kind, body: input.body, verifiedAt: null, createdAt: now, archivedAt: null });
      return video();
    },
    learn_set_video_note_archived: (a) => {
      state.video!.notes.find((n) => n.id === a.noteId)!.archivedAt = a.archived ? now : null;
      return video();
    },
    learn_record_video_activity: (a) => {
      const input = a.input as { typeKey: string; seconds: number; windowStart: number | null; response: never; fromPrompt: boolean };
      const type = TOOLS.videoSetup.english!.types.find((t) => t.key === input.typeKey)!;
      const v = state.video!;
      const activity = { id: nextId(), sessionId: v.id, typeKey: type.key, label: type.label, seconds: input.seconds, windowStartSeconds: input.windowStart, response: input.response, selfCheck: null, outcome: null, createdAt: now };
      v.activities.push(activity);
      if (input.fromPrompt) v.nextPauseAt = input.seconds + (v.pauseIntervalMinutes ?? 5) * 60;
      return { activity, reveal: type.retrievalFirst ? { windowStart: input.windowStart ?? 0, windowEnd: input.seconds, notes: v.notes, marks: [], segments: [], noTranscript: true } : null };
    },
    learn_save_video_check: (a) => ({ ...Object.assign(state.video!.activities.find((x) => x.id === a.activityId)!, { selfCheck: a.check }) }),
    learn_set_video_prediction: (a) => ({ ...Object.assign(state.video!.activities.find((x) => x.id === a.activityId)!, { outcome: a.outcome }) }),
    learn_finish_video: (a) => {
      if (state.video) {
        Object.assign(state.video, { endedAt: now, status: "completed", reflection: a.reflection, running: false });
        state.close = { ...state.close, session: state.video };
      }
      return copy(state.close);
    },
    learn_get_video_close: () => copy(state.close),
    learn_confirm_video_ideas: (a) => {
      const ideas = (a.ideas as string[]).filter((x) => !state.close.mainConcepts.includes(x));
      state.close.mainConcepts.push(...ideas);
      return copy(state.close);
    },
    learn_propose_video_cards: () => {
      state.close.candidates = state.close.session.notes.filter((n) => n.kind === "note" || n.kind === "question").map((n) => ({ ...TOOLS.sheets[0]!.proposals[0]!, id: n.id + 5000, sourceId: state.close.session.sourceId, title: n.body, body: "", videoSessionId: state.close.session.id }));
      return copy(state.close);
    },
    learn_verify_video_note: (a) => {
      state.close.verifyNotes = state.close.verifyNotes.map((n) => (n.id === a.noteId ? { ...n, verifiedAt: now } : n));
      state.toVerify = state.toVerify.filter((n) => n.id !== a.noteId);
      return null;
    },
    learn_schedule_video_follow_up: () => {
      state.close.followUps = TOOLS.followedClose.followUps;
      return copy(state.close);
    },
    learn_get_video_follow_up: () => TOOLS.followUp,
    learn_complete_video_follow_up: () => {
      state.followUps = [];
      return { followUp: { ...TOOLS.followedClose.followUps[0]!, doneAt: now }, notes: TOOLS.video.notes, cards: [] };
    },

    // Sessions of the user, exercises and plans.
    learn_get_focus_setup: (a) => TOOLS.focusSetup[a.domainId as string] ?? TOOLS.focusSetup.english,
    learn_preview_focus: (a) => {
      const input = a.input as FocusStartInput;
      if (input.stages.length === 0) throw invalid("stages", "Elige al menos una parte");
      const setup = TOOLS.focusSetup.english!;
      const each = Math.floor(input.plannedMinutes / input.stages.length);
      return input.stages.map((s, position) => ({ position, stage: s.stage, label: setup.stages.find((x) => x.key === s.stage)!.label, methodKey: s.methodKey, methodLabel: setup.stages.flatMap((x) => x.methods).find((m) => m.key === s.methodKey)?.label ?? null, minutes: s.minutes ?? each }));
    },
    learn_start_focus: (a) => {
      const input = a.input as FocusStartInput;
      const stages = (handlers.learn_preview_focus!(a) as FocusPreviewStage[]).map(({ minutes, ...s }) => ({ ...s, plannedMinutes: minutes, state: s.position === 0 ? "current" : "pending", activeSeconds: 0 }) as FocusSessionDetail["stages"][number]);
      state.focus = { ...TOOLS.focus, ...input, id: nextId(), stages, computedAt: now };
      return focus();
    },
    learn_get_open_focus: () => (state.focus?.endedAt === null ? focus() : null),
    learn_get_focus: focus,
    learn_record_focus_event: (a) => {
      const input = a.input as FocusEventInput;
      const f = state.focus!;
      if (input.kind === "pause" || input.kind === "resume") Object.assign(f, { running: input.kind === "resume", status: input.kind === "resume" ? "active" : "paused" });
      if (input.kind === "stage_complete" || input.kind === "stage_skip") {
        f.stages.find((s) => s.position === input.position)!.state = input.kind === "stage_complete" ? "done" : "skipped";
        const next = f.stages.find((s) => s.state === "pending");
        if (next) next.state = "current";
        f.currentPosition = next?.position ?? null;
      }
      return focus();
    },
    learn_save_focus_notes: (a) => {
      state.focus!.notes = (a.input as { notes: string }).notes;
      return null;
    },
    learn_mark_focus_card: () => null,
    learn_get_focus_cards: () => TOOLS.focusCards,
    learn_finish_focus: (a) => {
      const { difficulties, reflection, confidence } = a.input as FocusCompleteInput;
      Object.assign(state.focus!, { difficulties, reflection, confidence, status: "completed", endedAt: now, running: false });
      return focus();
    },
    learn_list_sessions: () => state.sessions,
    learn_get_methods: (a): DomainRegistry => ({ ...(TOOLS.methods[a.domainId as string] ?? TOOLS.methods.english!), coreMethods: TOOLS.coreMethods, references: TOOLS.references }),
    learn_generate_exercise: (a): GeneratedExercise => {
      const { methodKey, domainId } = a.input as { methodKey: string; domainId: string };
      const own = TOOLS.exercises.find((e) => e.methodKey === methodKey);
      if (own) return own.exercise;
      const m = [...TOOLS.methods[domainId]!.methods, ...TOOLS.coreMethods].find((x) => x.key === methodKey);
      const like = TOOLS.exercises.find((e) => e.exercise.status === "ready" && e.exercise.interaction === m?.interaction)!.exercise;
      const fields = m?.params.fields ?? [];
      return { ...like, methodKey, ...(fields.length > 0 && { fields }) } as GeneratedExercise;
    },
    learn_reveal_exercise: (a) => TOOLS.exercises.find((e) => e.methodKey === (a.input as { methodKey: string }).methodKey)?.feedback ?? TOOLS.exercises[0]!.feedback,
    learn_submit_exercise: (a): AttemptResult => {
      const input = a.input as AttemptInput;
      const like = TOOLS.results.find((r) => r.attempt.methodKey === input.methodKey) ?? TOOLS.results[0]!;
      const ticked = Object.values(input.answer.rubric).filter(Boolean).length;
      const outcome = input.answer.selfOutcome ?? (ticked > 0 ? "partial" : like.attempt.outcome);
      return { ...like, attempt: { ...like.attempt, id: nextId(), methodKey: input.methodKey, answer: input.answer, outcome, repeatsAttemptId: input.repeatsAttemptId } };
    },
    learn_get_portfolio: (a) => TOOLS.portfolio[a.domainId as string] ?? [],
    learn_get_practice_plans: () => copy(state.plans),
    learn_save_practice_plan: (a) => {
      const input = a.input as SkillPlanInput;
      if (input.frequencyPerWeek < 1 || input.frequencyPerWeek > 7) throw invalid("frequencyPerWeek", "Entre 1 y 7 veces por semana");
      const old = state.plans.plans.find((p) => p.id === a.id);
      if (old) Object.assign(old, input);
      else state.plans.plans.push({ ...TOOLS.plans.plans[0]!, ...input, id: nextId(), skillLabel: TOOLS.plans.skills.find((s) => s.key === input.skillKey)!.label });
      return copy(state.plans);
    },
    learn_set_practice_plan_status: (a) => {
      state.plans.plans.find((p) => p.id === a.id)!.status = a.status as PlanStatus;
      state.plans.queue.today = state.plans.queue.today.filter((t) => t.planId !== a.id);
      return copy(state.plans);
    },

    // Order, questions, uses and connections.
    learn_get_organization: () => copy(state.organization),
    learn_save_group: (a) => {
      const input = a.input as GroupInput;
      if (!input.name.trim()) throw invalid("name", "Escribe un nombre");
      const list = input.kind === "topic" ? state.organization.topics : state.organization.collections;
      const { name, parentId, domainId, description, archived } = input;
      const old = list.find((n) => n.id === input.id);
      if (old) Object.assign(old, { name, parentId, domainId, description, archived });
      else list.push({ id: nextId(), name, parentId, domainId, description, archived, itemCount: 0 });
      return copy(state.organization);
    },
    learn_rename_tag: (a) => {
      const { tags } = state.organization;
      const [one, twin] = [tags.find((t) => t.id === a.id)!, tags.find((t) => t.name === a.name && t.id !== a.id)];
      one.name = a.name as string;
      if (twin) {
        one.itemCount += twin.itemCount;
        state.organization.tags = tags.filter((t) => t !== twin);
      }
      return copy(state.organization);
    },
    learn_save_card_type: (a) => {
      const input = a.input as CardTypeInput;
      if (!input.label.trim()) throw invalid("label", "Escribe un nombre");
      const saved: CardType = { ...input, id: (a.id as number | null) ?? nextId(), key: "own", isBuiltin: false, archived: false, fields: input.fields.map((f, i) => ({ ...f, key: f.key || `own_${i}` })) };
      state.types = [...state.types.filter((t) => t.id !== saved.id), saved];
      return saved;
    },
    learn_list_card_questions: () => state.questions.filter((q) => !q.archivedAt),
    learn_save_card_question: (a) => {
      const input = a.input as PromptInput;
      if (!input.prompt.trim()) throw invalid("prompt", "Escribe la pregunta");
      const old = state.questions.find((q) => q.id === a.id);
      if (old) Object.assign(old, input, { userEdited: true });
      else state.questions.push({ ...TOOLS.questions[0]!, ...input, scheduler: "fsrs", id: nextId(), itemId: a.cardId as number, origin: "user" });
      return handlers.learn_list_card_questions!({});
    },
    learn_archive_card_question: (a) => {
      state.questions.find((q) => q.id === a.id)!.archivedAt = now;
      return handlers.learn_list_card_questions!({});
    },
    learn_regenerate_card_questions: () => handlers.learn_list_card_questions!({}),
    learn_record_card_use: (a) => {
      const { itemId, ...use } = a.input as { itemId: number; kind: string; description: string; occurredOn: string; correctsId: number | null };
      const c = rest.card(itemId);
      const old = c.card.applications.find((x) => x.id === use.correctsId);
      if (old) old.corrected = true;
      c.card.applications.unshift({ id: nextId(), ...use, corrected: false, createdAt: now });
      return copy(c);
    },
    learn_get_map: (a) => {
      const f = a.filter as GraphFilter;
      const { nodes, edges } = state.map;
      if (!f.center && !f.origin) return copy(state.map);
      const near = edges.filter((e) => (!f.origin || e.origin === f.origin) && (!f.center || sameNode(e.from, f.center) || sameNode(e.to, f.center)));
      return copy({ nodes: nodes.filter((n) => near.some((e) => sameNode(e.from, n) || sameNode(e.to, n))), edges: near, truncated: false, totalNodes: near.length });
    },
    learn_create_link: (a) => {
      const input = a.input as GraphLinkInput;
      if (sameNode(input.from, input.to)) throw invalid("to", "Una tarjeta no se conecta consigo misma");
      const id = nextId();
      for (const n of [input.from, input.to])
        if (!state.map.nodes.some((x) => sameNode(x, n))) state.map.nodes.push({ kind: n.kind, id: n.id, title: rest.titleOf(n.id), subtype: "", cardTypeKey: null, domains: [] });
      state.map.edges.push({ key: `m${id}`, ...input, label: "", linkId: id, origin: "manual", originLabel: "manual", crossDomain: false });
      return id;
    },
    learn_update_link: (a) => (Object.assign(state.map.edges.find((e) => e.linkId === a.id)!, a.input), null),
    learn_remove_link: (a) => {
      state.map.edges = state.map.edges.filter((e) => e.linkId !== a.id);
      return null;
    },

    // Goals, suggestions and reports.
    learn_get_goals: goals,
    learn_save_goal: (a) => {
      const input = a.input as GoalInput;
      if (!input.title.trim()) throw invalid("title", "Escribe un título");
      const milestones = input.milestones.map((m) => ({ ...m, id: m.id ?? nextId(), doneAt: null, reached: false }));
      const old = goal(a.id);
      const like = TOOLS.goals.goals.find((g) => g.measureKind === input.measureKind) ?? TOOLS.goals.goals[0]!;
      const next = { ...input, milestones, startedOn: input.startedOn ?? today };
      if (old) Object.assign(old, next);
      else state.goals.push({ ...(copy(like)), ...next, id: nextId(), checks: [], progress: { ...like.progress, current: 0, target: input.targetValue } });
      return goals();
    },
    learn_set_goal_status: (a) => {
      goal(a.id).status = a.status as GoalStatus;
      return goals();
    },
    learn_set_goal_step_done: (a) => {
      const step = state.goals.flatMap((g) => g.milestones).find((m) => m.id === a.stepId)!;
      Object.assign(step, { doneAt: a.done ? now : null, reached: a.done });
      return goals();
    },
    learn_add_goal_check: (a) => {
      const input = a.input as { goalId: number; occurredOn: string | null; note: string };
      const g = goal(input.goalId);
      g.checks.unshift({ id: nextId(), occurredOn: input.occurredOn ?? today, note: input.note, rubricRatio: null, voidsId: null, voided: false, createdAt: now });
      g.progress.current += 1;
      return goals();
    },
    learn_void_goal_check: (a) => {
      const g = state.goals.find((x) => x.checks.some((c) => c.id === a.checkId))!;
      g.checks.find((c) => c.id === a.checkId)!.voided = true;
      g.progress.current -= 1;
      return goals();
    },
    learn_get_suggestions: (a) => {
      const all = a.showAll ? TOOLS.suggestionsAll : TOOLS.suggestions;
      const items = all.items.filter((s) => !state.putOff.includes(s.fingerprint));
      return { ...all, items };
    },
    learn_put_off_suggestion: (a) => {
      state.putOff.push((a.input as { fingerprint: string }).fingerprint);
      return handlers.learn_get_suggestions!({ showAll: false });
    },
    learn_compare_periods: (a) => ({ ...(TOOLS.compare[a.domainId as string] ?? TOOLS.compare.humor!), period: a.period }),
    learn_list_reports: (): ReportSummary[] => state.reports.map(({ id, generatedAt, report: r }) => ({ id, generatedAt, kind: r.kind, periodStart: r.periodStart, periodEnd: r.periodEnd })),
    learn_make_report: (a) => {
      const like = a.month === null ? TOOLS.reports[1]! : TOOLS.reports[0]!;
      const made = { ...like, id: nextId(), generatedAt: now };
      state.reports.unshift(made);
      return made;
    },
    learn_get_report: (a) => state.reports.find((r) => r.id === a.id),
    learn_export_report: () => "informe-diciembre-2026.md",
    learn_get_timeline: () => [...state.timeline],
    learn_add_milestone: (a) => {
      const input = a.input as MilestoneInput;
      if (!input.title.trim()) throw invalid("title", "Escribe un título");
      state.timeline = [...state.timeline.filter((e) => e.milestoneId === null || e.milestoneId !== input.supersedes), { date: input.occurredOn, origin: "manual", title: input.title, domainId: input.domainId, note: input.note, milestoneId: nextId() }].sort((x, y) => x.date.localeCompare(y.date));
      return [...state.timeline];
    },

    // Data.
    learn_get_data_status: () => copy(state.data),
    learn_pick_import: () => IMPORT,
    learn_commit_import: (a) => {
      const created = (a.decisions as CardDecision[]).filter((d) => d.decision === "create").length;
      return { importId: 1, created, skippedDuplicate: 0, skippedUser: (a.decisions as CardDecision[]).length - created, errors: 1, itemIds: [] };
    },
    learn_export_data: () => "aprender-tarjetas.json",
    learn_create_backup: () => "aprender-2026-12-10.db",
    learn_pick_backup: () => ({ choice: 2, name: "aprender-2026-12-01.db", createdAt: "2026-12-01T09:00:00Z" }),
    learn_open_copy: (a) => ({ choice: 3, name: a.name, createdAt: state.data.copies.find((c) => c.name === a.name)!.createdAt }),
    learn_restore_backup: (a) => {
      if (a.word !== state.data.restoreWord) throw invalid("word", `Escribe ${state.data.restoreWord} para confirmarlo.`);
      return copy(state.data);
    },
    learn_delete_data: (a) => {
      if (a.words !== state.data.deleteWords) throw invalid("words", `Escribe ${state.data.deleteWords} para confirmarlo.`);
      if (a.keepCopy) state.data.copies.unshift({ name: "antes-de-borrar.db", reason: "delete", createdAt: now });
      else state.data.copies = [];
      return copy(state.data);
    },
  };
  /** What saving a card does to the note or the proposal it comes from. */
  const cardMade = (origin: CardOrigin | null | undefined, c: CardDetail) => {
    if (!origin) return;
    if (origin.from === "capture") {
      const n = note(origin.id);
      Object.assign(n.capture, { status: "processed", cardCount: n.capture.cardCount + 1 });
      n.cards.push({ itemId: c.card.id, title: c.card.content.title, domainId: c.card.content.domainId, createdAt: now } as CaptureCard);
      return;
    }
    const p = Object.assign(proposal(origin.id), { status: "approved" as const, itemId: c.card.id, itemTitle: c.card.content.title });
    const d = sheet(p.sourceId).detail;
    const page = d.excerpts.find((x) => x.id === p.excerptId)?.page ?? "";
    d.linkedItems.push({ citationId: nextId(), itemId: c.card.id, title: c.card.content.title, domainId: c.card.content.domainId, cardTypeLabel: c.card.cardType.label, excerptId: p.excerptId, timestampId: p.timestampId, page, timestampSeconds: null, createdAt: now, removedAt: null });
  };
  return { state, handlers, cardMade };
}
