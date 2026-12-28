// Commands of the tools of Aprender, next to the everyday ones of `api.ts`. Every rule lives in
// Rust: here there are only typed calls.
import { invoke } from "@tauri-apps/api/core";
import { utcOffsetMin } from "./api";
import type { FinishWorkshopInput } from "./bindings/FinishWorkshopInput";
import type { ApplicationInput } from "./bindings/learn/ApplicationInput";
import type { AttachmentInput } from "./bindings/learn/AttachmentInput";
import type { AttachmentOrigin } from "./bindings/learn/AttachmentOrigin";
import type { AttemptInput } from "./bindings/learn/AttemptInput";
import type { AttemptResult } from "./bindings/learn/AttemptResult";
import type { BackupChoice } from "./bindings/learn/BackupChoice";
import type { Candidate } from "./bindings/learn/Candidate";
import type { Capture } from "./bindings/learn/Capture";
import type { CaptureDetail } from "./bindings/learn/CaptureDetail";
import type { CaptureInput } from "./bindings/learn/CaptureInput";
import type { CaptureMove } from "./bindings/learn/CaptureMove";
import type { CardDecision } from "./bindings/learn/CardDecision";
import type { CardDetail } from "./bindings/learn/CardDetail";
import type { CardOrigin } from "./bindings/learn/CardOrigin";
import type { CardType } from "./bindings/learn/CardType";
import type { CardTypeInput } from "./bindings/learn/CardTypeInput";
import type { ChosenFile } from "./bindings/learn/ChosenFile";
import type { DataFormat } from "./bindings/learn/DataFormat";
import type { DataStatus } from "./bindings/learn/DataStatus";
import type { DomainAnalytics } from "./bindings/learn/DomainAnalytics";
import type { DomainRegistry } from "./bindings/learn/DomainRegistry";
import type { ExcerptInput } from "./bindings/learn/ExcerptInput";
import type { ExerciseFeedback } from "./bindings/learn/ExerciseFeedback";
import type { ExerciseInput } from "./bindings/learn/ExerciseInput";
import type { ExerciseRevealInput } from "./bindings/learn/ExerciseRevealInput";
import type { FocusCompleteInput } from "./bindings/learn/FocusCompleteInput";
import type { FocusEventInput } from "./bindings/learn/FocusEventInput";
import type { FocusMarkInput } from "./bindings/learn/FocusMarkInput";
import type { FocusNotesInput } from "./bindings/learn/FocusNotesInput";
import type { FocusPreviewStage } from "./bindings/learn/FocusPreviewStage";
import type { FocusScopeItems } from "./bindings/learn/FocusScopeItems";
import type { FocusSessionDetail } from "./bindings/learn/FocusSessionDetail";
import type { FocusSessionFilter } from "./bindings/learn/FocusSessionFilter";
import type { FocusSessionSummary } from "./bindings/learn/FocusSessionSummary";
import type { FocusSetup } from "./bindings/learn/FocusSetup";
import type { FocusStartInput } from "./bindings/learn/FocusStartInput";
import type { FollowUpAnswer } from "./bindings/learn/FollowUpAnswer";
import type { FollowUpInput } from "./bindings/learn/FollowUpInput";
import type { FollowUpQuestions } from "./bindings/learn/FollowUpQuestions";
import type { FollowUpResult } from "./bindings/learn/FollowUpResult";
import type { GeneratedExercise } from "./bindings/learn/GeneratedExercise";
import type { GoalCheckInput } from "./bindings/learn/GoalCheckInput";
import type { GoalInput } from "./bindings/learn/GoalInput";
import type { GoalStatus } from "./bindings/learn/GoalStatus";
import type { Goals } from "./bindings/learn/Goals";
import type { Graph } from "./bindings/learn/Graph";
import type { GraphFilter } from "./bindings/learn/GraphFilter";
import type { GraphLinkInput } from "./bindings/learn/GraphLinkInput";
import type { GraphLinkUpdate } from "./bindings/learn/GraphLinkUpdate";
import type { GroupInput } from "./bindings/learn/GroupInput";
import type { ImportChoice } from "./bindings/learn/ImportChoice";
import type { ImportSummary } from "./bindings/learn/ImportSummary";
import type { Inbox } from "./bindings/learn/Inbox";
import type { InboxCounts } from "./bindings/learn/InboxCounts";
import type { InboxView } from "./bindings/learn/InboxView";
import type { ItemInput } from "./bindings/learn/ItemInput";
import type { ManualCandidateInput } from "./bindings/learn/ManualCandidateInput";
import type { MarkInput } from "./bindings/learn/MarkInput";
import type { MilestoneInput } from "./bindings/learn/MilestoneInput";
import type { Organization } from "./bindings/learn/Organization";
import type { PauseAction } from "./bindings/learn/PauseAction";
import type { PausePrompt } from "./bindings/learn/PausePrompt";
import type { Period } from "./bindings/learn/Period";
import type { PlanStatus } from "./bindings/learn/PlanStatus";
import type { PortfolioEntry } from "./bindings/learn/PortfolioEntry";
import type { PracticePlans } from "./bindings/learn/PracticePlans";
import type { PredictionOutcome } from "./bindings/learn/PredictionOutcome";
import type { PromptInput } from "./bindings/learn/PromptInput";
import type { RecommendationFeedback } from "./bindings/learn/RecommendationFeedback";
import type { Recommendations } from "./bindings/learn/Recommendations";
import type { ReportSummary } from "./bindings/learn/ReportSummary";
import type { RetrievalPrompt } from "./bindings/learn/RetrievalPrompt";
import type { SaveSourceInput } from "./bindings/learn/SaveSourceInput";
import type { SelfCheck } from "./bindings/learn/SelfCheck";
import type { SessionEventKind } from "./bindings/learn/SessionEventKind";
import type { SkillPlanInput } from "./bindings/learn/SkillPlanInput";
import type { SourceFilter } from "./bindings/learn/SourceFilter";
import type { SourceLinkInput } from "./bindings/learn/SourceLinkInput";
import type { SourcePart } from "./bindings/learn/SourcePart";
import type { SourceSheet } from "./bindings/learn/SourceSheet";
import type { SourceSummary } from "./bindings/learn/SourceSummary";
import type { StoredReport } from "./bindings/learn/StoredReport";
import type { TimelineEvent } from "./bindings/learn/TimelineEvent";
import type { TranscriptInput } from "./bindings/learn/TranscriptInput";
import type { VideoActivity } from "./bindings/learn/VideoActivity";
import type { VideoActivityInput } from "./bindings/learn/VideoActivityInput";
import type { VideoActivityResult } from "./bindings/learn/VideoActivityResult";
import type { VideoAddress } from "./bindings/learn/VideoAddress";
import type { VideoConsolidation } from "./bindings/learn/VideoConsolidation";
import type { VideoNoteInput } from "./bindings/learn/VideoNoteInput";
import type { VideoSession } from "./bindings/learn/VideoSession";
import type { VideoSetup } from "./bindings/learn/VideoSetup";
import type { VideoStartInput } from "./bindings/learn/VideoStartInput";
import type { VideosPending } from "./bindings/learn/VideosPending";
import type { WorkshopEnd } from "./bindings/learn/WorkshopEnd";
import type { WorkshopRun } from "./bindings/learn/WorkshopRun";
import type { WorkshopSaveInput } from "./bindings/learn/WorkshopSaveInput";
import type { WorkshopView } from "./bindings/learn/WorkshopView";

export const tools = {
  // Cards that start from a note or a proposal.
  /** A card filled in with what a note or a proposal has. Nothing is saved. */
  prepareCard: (origin: CardOrigin, domainId: string | null, cardTypeId: number | null) => invoke<ItemInput>("learn_prepare_card", { origin, domainId, cardTypeId }),
  // Things jotted down in passing, waiting to become something.
  saveCapture: (id: number | null, input: CaptureInput) => invoke<Capture>("learn_save_capture", { id, input }),
  listCaptures: (view: InboxView) => invoke<Inbox>("learn_list_captures", { view }),
  countCaptures: () => invoke<InboxCounts>("learn_count_captures"),
  getCapture: (id: number) => invoke<CaptureDetail>("learn_get_capture", { id }),
  moveCapture: (id: number, change: CaptureMove) => invoke<Capture>("learn_move_capture", { id, change }),
  deleteCapture: (id: number) => invoke<null>("learn_delete_capture", { id }),
  mergeCaptures: (id: number, otherIds: number[]) => invoke<CaptureDetail>("learn_merge_captures", { id, otherIds }),
  /** Makes a source with what the note has. The note keeps waiting: a card can still come from it. */
  makeSourceFromCapture: (id: number) => invoke<CaptureDetail>("learn_make_source_from_capture", { id }),
  // Where what is learnt comes from: the sheet of a source comes back whole after every change.
  listSources: (filter: SourceFilter) => invoke<SourceSummary[]>("learn_list_sources", { filter }),
  getSource: (id: number) => invoke<SourceSheet>("learn_get_source", { id }),
  saveSource: (input: SaveSourceInput) => invoke<SourceSheet>("learn_save_source", { input }),
  setSourceArchived: (id: number, archived: boolean) => invoke<SourceSheet>("learn_set_source_archived", { id, archived }),
  addSourceQuote: (sourceId: number, input: ExcerptInput) => invoke<SourceSheet>("learn_add_source_quote", { sourceId, input }),
  addSourceMark: (input: MarkInput) => invoke<SourceSheet>("learn_add_source_mark", { input }),
  /** Notes, an outline or another text of the user about the source. */
  addSourceText: (sourceId: number, input: AttachmentInput) => invoke<SourceSheet>("learn_add_source_text", { sourceId, input }),
  setSourcePartArchived: (part: SourcePart, id: number, archived: boolean) => invoke<SourceSheet>("learn_set_source_part_archived", { part, id, archived }),
  /** A transcript the user pasted. */
  addTranscript: (sourceId: number, input: TranscriptInput) => invoke<SourceSheet>("learn_add_transcript", { sourceId, input }),
  /** A transcript of a file the user chooses. `null` when they cancel. */
  pickTranscript: (sourceId: number, origin: AttachmentOrigin) => invoke<SourceSheet | null>("learn_pick_transcript", { sourceId, origin }),
  /** Turns pieces of a transcript into a quote with its minutes and proposes a card with it. */
  quoteTranscript: (sourceId: number, attachmentId: number, ordinals: number[]) => invoke<SourceSheet>("learn_quote_transcript", { sourceId, attachmentId, ordinals }),
  /** Proposes cards with the ideas, quotes and marks of the source. The ones already seen stay. */
  proposeCards: (sourceId: number) => invoke<SourceSheet>("learn_propose_cards", { sourceId }),
  addProposal: (input: ManualCandidateInput) => invoke<SourceSheet>("learn_add_proposal", { input }),
  setProposalRejected: (id: number, rejected: boolean) => invoke<Candidate>("learn_set_proposal_rejected", { id, rejected }),
  /** Adds the source to a card that already exists. */
  linkSource: (input: SourceLinkInput) => invoke<SourceSheet>("learn_link_source", { input }),
  /** Opens the link of a source in the browser. Returns what to do when the site cannot start at the minute of the mark. */
  openSource: (id: number, markId: number | null) => invoke<string | null>("learn_open_source", { id, markId }),
  /** The dialog to choose a video of this computer. The file is neither copied nor read. */
  pickVideo: () => invoke<ChosenFile | null>("learn_pick_video"),
  // Sessions with a video: notes, pauses to remember, close and follow-up.
  getVideoAddress: (sourceId: number, startSeconds: number) => invoke<VideoAddress>("learn_get_video_address", { sourceId, startSeconds }),
  getVideoSetup: (domainId: string) => invoke<VideoSetup>("learn_get_video_setup", { domainId }),
  getVideosPending: () => invoke<VideosPending>("learn_get_videos_pending"),
  startVideo: (input: VideoStartInput) => invoke<VideoSession>("learn_start_video", { input }),
  getVideoSession: (id: number) => invoke<VideoSession>("learn_get_video_session", { id }),
  /** Pause or resume, with the second the video is at. */
  recordVideoEvent: (id: number, kind: SessionEventKind, position: number | null) => invoke<VideoSession>("learn_record_video_event", { id, kind, position }),
  /** Saves the second the video is at every so often, in case the app closes. */
  touchVideo: (id: number, position: number) => invoke<null>("learn_touch_video", { id, position }),
  setVideoPauses: (id: number, intervalMinutes: number | null, activityKeys: string[] | null, position: number) =>
    invoke<VideoSession>("learn_set_video_pauses", { id, intervalMinutes, activityKeys, position }),
  /** What to do in the pause that is due at `position`, if there is one. */
  getVideoPause: (id: number, position: number) => invoke<PausePrompt | null>("learn_get_video_pause", { id, position }),
  resolveVideoPause: (id: number, position: number, action: PauseAction) => invoke<VideoSession>("learn_resolve_video_pause", { id, position, action }),
  addVideoNote: (id: number, input: VideoNoteInput) => invoke<VideoSession>("learn_add_video_note", { id, input }),
  setVideoNoteArchived: (noteId: number, archived: boolean) => invoke<VideoSession>("learn_set_video_note_archived", { noteId, archived }),
  /** Saves what was remembered in a pause and only then returns the notes of that part. */
  recordVideoActivity: (input: VideoActivityInput) => invoke<VideoActivityResult>("learn_record_video_activity", { input }),
  saveVideoCheck: (activityId: number, check: SelfCheck) => invoke<VideoActivity>("learn_save_video_check", { activityId, check }),
  setVideoPrediction: (activityId: number, outcome: PredictionOutcome) => invoke<VideoActivity>("learn_set_video_prediction", { activityId, outcome }),
  finishVideo: (id: number, reflection: string, position: number | null) => invoke<VideoConsolidation>("learn_finish_video", { id, reflection, position }),
  /** What is left of a finished video: ideas, questions, doubts, proposals and the next time. */
  getVideoClose: (id: number) => invoke<VideoConsolidation>("learn_get_video_close", { id }),
  confirmVideoIdeas: (id: number, ideas: string[]) => invoke<VideoConsolidation>("learn_confirm_video_ideas", { id, ideas }),
  proposeVideoCards: (id: number) => invoke<VideoConsolidation>("learn_propose_video_cards", { id }),
  verifyVideoNote: (noteId: number) => invoke<null>("learn_verify_video_note", { noteId }),
  scheduleVideoFollowUp: (input: FollowUpInput) => invoke<VideoConsolidation>("learn_schedule_video_follow_up", { input }),
  getVideoFollowUp: (id: number) => invoke<FollowUpQuestions>("learn_get_video_follow_up", { id }),
  /** Saves what was remembered and only then returns the notes. No card changes. */
  completeVideoFollowUp: (id: number, answers: FollowUpAnswer[]) => invoke<FollowUpResult>("learn_complete_video_follow_up", { id, answers }),
  // Sessions the user sets up: parts, cards and time.
  getFocusSetup: (domainId: string) => invoke<FocusSetup>("learn_get_focus_setup", { domainId }),
  /** How the minutes are shared among the chosen parts, before starting. */
  previewFocus: (input: FocusStartInput) => invoke<FocusPreviewStage[]>("learn_preview_focus", { input }),
  startFocus: (input: FocusStartInput) => invoke<FocusSessionDetail>("learn_start_focus", { input }),
  /** The session the user set up and did not finish, if any. One of the daily ones does not count: it ends by itself. */
  getOpenFocus: () => invoke<FocusSessionDetail | null>("learn_get_open_focus"),
  getFocus: (id: number) => invoke<FocusSessionDetail>("learn_get_focus", { id }),
  recordFocusEvent: (input: FocusEventInput) => invoke<FocusSessionDetail>("learn_record_focus_event", { input }),
  saveFocusNotes: (input: FocusNotesInput) => invoke<null>("learn_save_focus_notes", { input }),
  /** Without a session of the path, the one left halfway or the next. */
  getWorkshop: (domainId: string, moduleKey: string | null) => invoke<WorkshopView>("learn_get_workshop", { domainId, moduleKey }),
  startWorkshop: (domainId: string, moduleKey: string) => invoke<WorkshopRun>("learn_start_workshop", { domainId, moduleKey }),
  saveWorkshop: (input: WorkshopSaveInput) => invoke<null>("learn_save_workshop", { input }),
  recordWorkshop: (input: FocusEventInput) => invoke<WorkshopRun>("learn_record_workshop", { input }),
  finishWorkshop: (input: Omit<FinishWorkshopInput, "utc_offset_minutes">) =>
    invoke<WorkshopEnd>("learn_finish_workshop", { input: { ...input, utc_offset_minutes: utcOffsetMin() } satisfies FinishWorkshopInput }),
  /** Marks a card as looked at or made in the session. */
  markFocusCard: (input: FocusMarkInput) => invoke<null>("learn_mark_focus_card", { input }),
  /** Cards of the session to look at, the new ones apart. */
  getFocusCards: (id: number) => invoke<FocusScopeItems>("learn_get_focus_cards", { id }),
  finishFocus: (input: FocusCompleteInput) => invoke<FocusSessionDetail>("learn_finish_focus", { input }),
  /** Newest first, of both kinds of session. */
  listSessions: (filter: FocusSessionFilter) => invoke<FocusSessionSummary[]>("learn_list_sessions", { filter }),
  // Methods with their exercises, own work and skill plans.
  getMethods: (domainId: string) => invoke<DomainRegistry>("learn_get_methods", { domainId }),
  generateExercise: (input: ExerciseInput) => invoke<GeneratedExercise>("learn_generate_exercise", { input }),
  /** The answer of an exercise. The interface asks for it once the user has tried. */
  revealExercise: (input: ExerciseRevealInput) => invoke<ExerciseFeedback>("learn_reveal_exercise", { input }),
  submitExercise: (input: AttemptInput) => invoke<AttemptResult>("learn_submit_exercise", { input }),
  /** What the user wrote and said, newest first. */
  getPortfolio: (domainId: string) => invoke<PortfolioEntry[]>("learn_get_portfolio", { domainId }),
  getPracticePlans: () => invoke<PracticePlans>("learn_get_practice_plans", { utcOffsetMinutes: utcOffsetMin() }),
  savePracticePlan: (id: number | null, input: SkillPlanInput) => invoke<PracticePlans>("learn_save_practice_plan", { id, input }),
  setPracticePlanStatus: (id: number, status: PlanStatus) => invoke<PracticePlans>("learn_set_practice_plan_status", { id, status }),
  // Topics, collections, tags, own types of card and questions of a card.
  getOrganization: () => invoke<Organization>("learn_get_organization"),
  saveGroup: (input: GroupInput) => invoke<Organization>("learn_save_group", { input }),
  /** Changes the name of a tag in every card. If another one already has it, both become one. */
  renameTag: (id: number, name: string) => invoke<Organization>("learn_rename_tag", { id, name }),
  saveCardType: (id: number | null, input: CardTypeInput) => invoke<CardType>("learn_save_card_type", { id, input }),
  listCardQuestions: (cardId: number) => invoke<RetrievalPrompt[]>("learn_list_card_questions", { cardId }),
  saveCardQuestion: (cardId: number, id: number | null, input: PromptInput) => invoke<RetrievalPrompt[]>("learn_save_card_question", { cardId, id, input }),
  /** Stops asking a question. What was answered to it stays. */
  archiveCardQuestion: (cardId: number, id: number) => invoke<RetrievalPrompt[]>("learn_archive_card_question", { cardId, id }),
  /** Makes again the questions that come from the fields of the card. The user's own stay. */
  regenerateCardQuestions: (cardId: number) => invoke<RetrievalPrompt[]>("learn_regenerate_card_questions", { cardId }),
  /** The user used the card outside the app. */
  recordCardUse: (input: ApplicationInput) => invoke<CardDetail>("learn_record_card_use", { input }),
  // Connections between cards.
  getMap: (filter: GraphFilter) => invoke<Graph>("learn_get_map", { filter }),
  createLink: (input: GraphLinkInput) => invoke<number>("learn_create_link", { input }),
  updateLink: (id: number, input: GraphLinkUpdate) => invoke<null>("learn_update_link", { id, input }),
  removeLink: (id: number) => invoke<null>("learn_remove_link", { id }),
  // Goals of Aprender and what the engine suggests.
  getGoals: () => invoke<Goals>("learn_get_goals", { utcOffsetMinutes: utcOffsetMin() }),
  saveGoal: (id: number | null, input: GoalInput) => invoke<Goals>("learn_save_goal", { id, input }),
  setGoalStatus: (id: number, status: GoalStatus) => invoke<Goals>("learn_set_goal_status", { id, status }),
  setGoalStepDone: (stepId: number, done: boolean) => invoke<Goals>("learn_set_goal_step_done", { stepId, done }),
  addGoalCheck: (input: GoalCheckInput) => invoke<Goals>("learn_add_goal_check", { input }),
  /** Takes back a check noted by mistake. Both stay in the history. */
  voidGoalCheck: (checkId: number) => invoke<Goals>("learn_void_goal_check", { checkId }),
  getSuggestions: (showAll: boolean) => invoke<Recommendations>("learn_get_suggestions", { showAll, utcOffsetMinutes: utcOffsetMin() }),
  /** With a day, the suggestion waits until then. Without it, it leaves until its data changes. */
  putOffSuggestion: (input: RecommendationFeedback) => invoke<Recommendations>("learn_put_off_suggestion", { input }),
  // Periods side by side, reports and milestones.
  comparePeriods: (domainId: string, period: Period) => invoke<DomainAnalytics>("learn_compare_periods", { domainId, period }),
  listReports: () => invoke<ReportSummary[]>("learn_list_reports"),
  /** Without a month, the report is of the whole year. */
  makeReport: (year: number, month: number | null) => invoke<StoredReport>("learn_make_report", { year, month }),
  getReport: (id: number) => invoke<StoredReport>("learn_get_report", { id }),
  /** Saves a report where the user says. Returns the name of the file, or `null` if they cancel. */
  exportReport: (id: number) => invoke<string | null>("learn_export_report", { id }),
  getTimeline: () => invoke<TimelineEvent[]>("learn_get_timeline"),
  addMilestone: (input: MilestoneInput) => invoke<TimelineEvent[]>("learn_add_milestone", { input }),
  // Import, export, copies and deletion. The dialogs are opened in Rust: no path crosses the bridge.
  getDataStatus: () => invoke<DataStatus>("learn_get_data_status"),
  /** Reads a file with cards and says what would come out of it. Nothing is saved. */
  pickImport: () => invoke<ImportChoice | null>("learn_pick_import"),
  commitImport: (choice: number, decisions: CardDecision[]) => invoke<ImportSummary>("learn_commit_import", { choice, decisions }),
  /** Saves the data where the user says. Returns the name of the file, or `null` if they cancel. */
  exportData: (format: DataFormat) => invoke<string | null>("learn_export_data", { format }),
  createBackup: () => invoke<string | null>("learn_create_backup"),
  /** Checks a copy whole. The data stay as they are until the user confirms. */
  pickBackup: () => invoke<BackupChoice | null>("learn_pick_backup"),
  /** The same with a copy the app made, by the name `learn_get_data_status` gives. */
  openCopy: (name: string) => invoke<BackupChoice>("learn_open_copy", { name }),
  restoreBackup: (choice: number, word: string) => invoke<DataStatus>("learn_restore_backup", { choice, word }),
  /** Deletes everything of Aprender. Without `keep_copy`, the copies the app made go too. */
  deleteData: (words: string, keepCopy: boolean) => invoke<DataStatus>("learn_delete_data", { words, keepCopy }),
};
