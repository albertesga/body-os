import type { IslandInput } from "../../ipc/bindings/IslandInput";
import type { PlanIsland } from "../../ipc/bindings/PlanIsland";

/** A saved island, as it goes back to Rust. With `id: null` it is created again. */
export const toInput = (i: PlanIsland): IslandInput => ({
  id: i.id,
  date: i.date,
  start_min: i.start_min,
  duration_min: i.duration_min,
  theme_id: i.theme_id,
  title: i.session ? null : i.title,
  note: i.note,
  done: i.done,
  calendar_entry_id: i.session?.calendar_entry_id ?? null,
});
