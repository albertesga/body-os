import userEvent from "@testing-library/user-event";
import { mockBackend, PROFILE } from "./fixtures";
import { mockLearnState, type LearnOptions } from "./learnFixtures";

export type Handlers = NonNullable<Parameters<typeof mockBackend>[1]>;

/** Aprender ready, with its cards, notes, sources, goals and history. */
export function learnBackend(handlers: Handlers = {}, o: LearnOptions = {}) {
  const learn = mockLearnState(o);
  const backend = mockBackend({ profile: PROFILE }, { ...learn.handlers, get_app_preferences: () => ({ online_videos: true }), ...handlers });
  return { learn, tools: learn.tools, backend, user: userEvent.setup() };
}
