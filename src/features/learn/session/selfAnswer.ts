import type { Answer } from "./useRecorder";

/** How the user judges an answer that only they can compare. */
export const SELF: { rating: 1 | 2 | 3; label: string; outcome: "fail" | "partial" | "success" }[] = [
  { rating: 1, label: "No me salió", outcome: "fail" },
  { rating: 2, label: "A medias", outcome: "partial" },
  { rating: 3, label: "Me salió", outcome: "success" },
];

/** The answer of the option number `n`, from 1. */
export function selfAnswer(n: number): Answer | undefined {
  const s = SELF[n - 1];
  return s && { ok: s.rating > 1, rating: s.rating, attempt: { selfOutcome: s.outcome } };
}
