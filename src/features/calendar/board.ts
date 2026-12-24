// Shared by the boards of the calendar: one week and the typical one.
export const DRAG_TYPE = "application/x-bodyos-entry";

/** An activity that goes away leaves the focus on the add button of its day. */
export function focusAdd(from: HTMLElement) {
  from.closest(".day")?.querySelector<HTMLElement>(".day-add")?.focus();
}
