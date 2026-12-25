// How the steps of a session follow each other, and how a due review becomes one.
import type { QueueItem } from "../../../ipc/bindings/learn/QueueItem";
import type { Step } from "../../../ipc/bindings/learn/Step";

/** Inserts the repeat of a missed question before the final production (or at the end). It
 * counts as practice: nothing is recorded again. */
export function withRepeat(steps: Step[], at: number): Step[] {
  const missed = steps[at];
  if (!missed) return steps;
  const again: Step = { ...missed, id: `${missed.id}-again`, record: { kind: "none" }, pairs: missed.pairs.map((p) => ({ ...p, promptId: null })) };
  const use = steps.findIndex((s, i) => i > at && s.phase === "use");
  const where = use === -1 ? steps.length : use;
  return [...steps.slice(0, where), again, ...steps.slice(where)];
}

/** The same order for the same question, and never the right one. */
function mixed<T>(list: T[], seed: number): T[] {
  if (list.length < 2) return list;
  const by = 1 + (seed % (list.length - 1));
  return [...list.slice(by), ...list.slice(0, by)];
}

type TimelineItem = { id: number; title: string };
const timelineItems = (context: unknown): TimelineItem[] => {
  const items = (context as { items?: unknown } | null)?.items;
  return Array.isArray(items) ? (items as TimelineItem[]) : [];
};

/** A due question of the queue as a step: attempt first, then the answer. */
export function reviewStep(q: QueueItem): Step {
  const p = q.prompt;
  const base: Step = {
    id: `review-${p.id}`,
    phase: "recall",
    format: "recall",
    itemIds: [p.itemId],
    question: p.prompt,
    detail: "",
    options: [],
    correct: [],
    pairs: [],
    accepted: [],
    target: null,
    answer: p.answer,
    explanation: "",
    hints: [],
    speak: null,
    seconds: null,
    minResponses: 0,
    criteria: [],
    task: null,
    record: { kind: "review", promptId: p.id },
  };
  if (p.questionType === "multiple_choice" && p.options.includes(p.answer)) return { ...base, format: "choice", options: p.options.map((text) => ({ id: text, text })), correct: [p.answer] };
  if (p.questionType === "cloze" && p.answer) return { ...base, format: "gap", accepted: [p.answer] };
  const items = timelineItems(p.context);
  if (p.questionType === "timeline_reconstruction" && items.length > 1) {
    const options = items.map((i) => ({ id: String(i.id), text: i.title }));
    return { ...base, format: "timeline", options: mixed(options, p.id), correct: options.map((o) => o.id) };
  }
  return base;
}
