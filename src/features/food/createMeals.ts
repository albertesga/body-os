import { api } from "../../ipc/api";
import type { MealWeekResult } from "../../ipc/bindings/MealWeekResult";
import { addDays, parseIso, weekStart } from "../../shared/dates";

/** Fills the empty meals from today. At the weekend, also the next week: it is the one to
 * shop for. */
export async function createMeals(today: string): Promise<MealWeekResult> {
  const now = await api.fillMealWeek(today, today, false);
  if (![0, 6].includes(parseIso(today).getDay())) return now;
  const next = await api.fillMealWeek(addDays(weekStart(today), 7), today, false);
  return { created: now.created + next.created, replaced: now.replaced + next.replaced, empty: now.empty + next.empty };
}
