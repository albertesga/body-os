// Goals of Aprender: what each one counts, in the words of the form, and the date it has.
import type { Goal } from "../../../ipc/bindings/learn/Goal";
import type { GoalInput } from "../../../ipc/bindings/learn/GoalInput";
import type { GoalTemplate } from "../../../ipc/bindings/learn/GoalTemplate";
import { formatNumber } from "../../../shared/units";
import { countOf, longDate } from "../labels";

export type Counted = "remember" | "long" | "use" | "create" | "practise" | "own";
export const COUNTED: { id: Counted; label: string }[] = [
  { id: "remember", label: "Tarjetas que recuerdo sin mirar" },
  { id: "long", label: "Tarjetas que recuerdo al cabo de mucho tiempo" },
  { id: "use", label: "Tarjetas que uso de verdad" },
  { id: "create", label: "Tarjetas que creo yo" },
  { id: "practise", label: "Veces que me sale bien una práctica" },
  { id: "own", label: "Lo que apunto yo" },
];
const STATUS_OF: Partial<Record<Counted, string>> = { remember: "retrieved", long: "consolidated", use: "applied" };
export const countsCards = (c: Counted) => c === "create" || c in STATUS_OF;

type Measured = Pick<GoalInput, "measureKind" | "measure">;

export function countedOf(g: Measured): Counted {
  switch (g.measureKind) {
    case "cards_created":
      return "create";
    case "practice_successes":
      return "practise";
    case "manual_checks":
      return "own";
    default:
      return g.measure.minStatus === "applied" ? "use" : g.measure.minStatus === "retrieved" ? "remember" : "long";
  }
}

/** What is counted, keeping the topic, the method and the cards the goal already had. */
export function measureOf(c: Counted, before: GoalInput, cardTypeKey: string | null): Measured {
  const same = countedOf(before) === c;
  const cards = countsCards(c);
  return {
    measureKind: cards ? (c === "create" ? "cards_created" : "cards_status") : c === "practise" ? "practice_successes" : "manual_checks",
    measure: {
      cardTypeKey: cards ? cardTypeKey : null,
      topicId: cards ? before.measure.topicId : null,
      minStatus: STATUS_OF[c] ?? null,
      methodKey: c === "practise" && same ? before.measure.methodKey : null,
      linkedCards: cards && before.measure.linkedCards,
    },
  };
}

export const emptyGoal = (domainId: string): GoalInput => ({
  domainId,
  title: "",
  startLevel: "",
  targetValue: 10,
  unit: "tarjetas",
  deadlineOn: null,
  priority: 2,
  measureKind: "cards_status",
  measure: { cardTypeKey: null, topicId: null, minStatus: "retrieved", methodKey: null, linkedCards: false },
  startedOn: null,
  milestones: [],
  cardIds: [],
  skillKeys: [],
});

export const goalFrom = (t: GoalTemplate): GoalInput => ({
  ...emptyGoal(t.domainId),
  title: t.title,
  targetValue: t.targetValue,
  unit: t.unit,
  measureKind: t.measureKind,
  measure: { cardTypeKey: t.cardTypeKey, topicId: t.topicId, minStatus: t.minStatus, methodKey: t.methodKey, linkedCards: false },
  skillKeys: t.skillKey ? [t.skillKey] : [],
});

/** The goal as it is, to change it. */
export const inputOf = (g: Goal): GoalInput => ({
  domainId: g.domainId,
  title: g.title,
  startLevel: g.startLevel,
  targetValue: g.targetValue,
  unit: g.unit,
  deadlineOn: g.deadlineOn,
  priority: g.priority,
  measureKind: g.measureKind,
  measure: g.measure,
  startedOn: g.startedOn,
  milestones: g.milestones.map(({ id, title, targetValue }) => ({ id, title, targetValue })),
  cardIds: g.cardIds,
  skillKeys: g.skillKeys,
});

export const isOpen = (g: Goal) => g.status === "active" || g.status === "paused";
export const isReached = (g: Goal) => g.progress.current >= g.progress.target;

/** What the date asks for. It never counts the days that have gone by since. */
export function dateText(g: Goal): string {
  if (!g.deadlineOn) return "";
  const day = longDate(g.deadlineOn);
  if (g.deadline.state === "passed") return `La fecha era el ${day}. Puedes poner otra.`;
  if (g.deadline.state !== "pace") return `Para el ${day}.`;
  const { perWeek, daysLeft } = g.deadline;
  return `Para el ${day}, en ${countOf(daysLeft, "día", "días")}: unas ${formatNumber(perWeek)} por semana.`;
}
