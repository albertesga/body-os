import { useCallback, useRef, useState } from "react";
import { api, errorMessage } from "../../../ipc/api";
import type { AttemptAnswer } from "../../../ipc/bindings/learn/AttemptAnswer";
import type { Step } from "../../../ipc/bindings/learn/Step";

/** 1 Otra vez, 2 Difícil, 3 Bien. */
export type Rating = 1 | 2 | 3;

export interface Answer {
  ok: boolean;
  rating: Rating;
  text?: string;
  /** Cards of a matching board that were not right at the first try. */
  missed?: number[];
  /** What a practice attempt saves besides the outcome. */
  attempt?: Partial<AttemptAnswer>;
  /** Accepted by the check as a slight typo: the user can say that it was not that. */
  typo?: boolean;
  /** Verdict line, when it is not the usual one. */
  headline?: string;
}

/** What an answer became in the history. */
type Saved = { review: number } | { attempt: number } | null;
type Job = () => Promise<Saved>;

const OUTCOMES = { 1: "fail", 2: "partial", 3: "success" } as const;
const EMPTY: AttemptAnswer = { text: "", selfOutcome: null, choice: null, order: [], fields: {}, responses: [], rubric: {}, notes: "" };

/** Saves each answer as it is given, in the background: the next question never waits for the
 * disk. A failed write is kept and offered again; `settle` waits for the ones in progress.
 * Without `sessionId` the answers belong to a single exercise. */
export function useRecorder({ domainId, sessionId }: { domainId: string; sessionId?: number }) {
  const saved = useRef(new Map<string, Promise<Saved>>());
  const failed = useRef<{ key: string; job: Job }[]>([]);
  // Latest rating of each step: a retry after a correction saves the corrected one.
  const ratings = useRef(new Map<string, Rating>());
  const attempts = useRef(new Map<string, (repeats: number | null) => Promise<Saved>>());
  const [error, setError] = useState<string>();

  const run = useCallback((key: string, job: Job) => {
    const p = job().catch((e: unknown) => {
      failed.current.push({ key, job });
      setError(errorMessage(e));
      return null;
    });
    saved.current.set(key, p);
  }, []);

  const save = useCallback(
    (step: Step, a: Answer, shownAt: Date) => {
      const seconds = Math.round((Date.now() - shownAt.getTime()) / 1000);
      ratings.current.set(step.id, a.rating);
      const review = (promptId: number, rating: () => number) => async () => {
        const r = await api.recordReview({
          promptId,
          rating: rating(),
          shownAt: shownAt.toISOString(),
          answerText: a.text ?? "",
          feedback: "",
          perceivedDifficulty: null,
          origin: sessionId === undefined ? "review" : "focus",
          focusSessionId: sessionId ?? null,
        });
        return { review: r.reviewId };
      };
      for (const p of step.pairs) {
        if (p.promptId !== null) run(`${step.id}:${p.itemId}`, review(p.promptId, () => (a.missed?.includes(p.itemId) ? 1 : 3)));
      }
      const r = step.record;
      if (r.kind === "review") run(step.id, review(r.promptId, () => ratings.current.get(step.id) ?? a.rating));
      if (r.kind === "practice") {
        const submit = async (repeats: number | null) => {
          const id = await api.recordPractice({
            attempt: {
              domainId,
              methodKey: r.methodKey,
              itemIds: r.itemIds,
              seed: 0,
              // Checked by the app: the verdict is the outcome. Rubrics, orders and
              // self-assessments bring their own.
              answer: { ...EMPTY, text: a.text ?? "", ...(a.attempt ?? { selfOutcome: OUTCOMES[ratings.current.get(step.id) ?? a.rating] }) },
              durationSeconds: seconds,
              repeatsAttemptId: repeats,
              focusSessionId: sessionId ?? null,
              stagePosition: sessionId === undefined ? null : 0,
            },
            promptId: r.promptId,
          });
          return { attempt: id };
        };
        attempts.current.set(step.id, submit);
        run(step.id, () => submit(null));
      }
    },
    [domainId, sessionId, run],
  );

  /** The user disagrees with the verdict: a new entry corrects the first one, which is never
   * rewritten. */
  const correct = useCallback(
    (stepId: string, rating: Rating) => {
      const first = saved.current.get(stepId);
      if (!first) return;
      ratings.current.set(stepId, rating);
      run(stepId, async () => {
        const entry = await first;
        if (entry === null) return null; // Not saved yet: retrying it uses the new rating.
        if ("review" in entry) return { review: (await api.correctReview(entry.review, rating)).reviewId };
        return (await attempts.current.get(stepId)?.(entry.attempt)) ?? null;
      });
    },
    [run],
  );

  const retry = useCallback(() => {
    const jobs = failed.current;
    failed.current = [];
    setError(undefined);
    for (const j of jobs) run(j.key, j.job);
  }, [run]);

  const settle = useCallback(async () => {
    await Promise.all(saved.current.values());
  }, []);

  return { save, correct, retry, settle, error };
}
