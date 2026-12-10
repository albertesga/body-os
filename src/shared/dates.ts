// Local civil dates (YYYY-MM-DD). The calendar works with days, not instants: the
// UI decides "today" in the user's zone and Rust validates the strings.

const pad = (n: number) => String(n).padStart(2, "0");

export function toIso(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function parseIso(s: string): Date {
  const [y = 2000, m = 1, d = 1] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function todayIso(now: Date = new Date()): string {
  return toIso(now);
}

export function addDays(s: string, n: number): string {
  const d = parseIso(s);
  d.setDate(d.getDate() + n);
  return toIso(d);
}

/** Monday of the ISO week. */
export function weekStart(s: string): string {
  const d = parseIso(s);
  const iso = (d.getDay() + 6) % 7; // Monday = 0
  return addDays(s, -iso);
}

export function monthStart(s: string): string {
  return `${s.slice(0, 7)}-01`;
}

export function addMonths(s: string, n: number): string {
  const d = parseIso(monthStart(s));
  d.setMonth(d.getMonth() + n);
  return toIso(d);
}

/** Days shown by a month grid: whole ISO weeks covering the month. */
export function monthGrid(s: string): string[] {
  const first = monthStart(s);
  const next = addMonths(first, 1);
  const out: string[] = [];
  for (let d = weekStart(first); d < next || weekStart(d) !== d; d = addDays(d, 1)) out.push(d);
  return out;
}

const WEEKDAYS = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
const MONTHS = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

export function weekdayName(s: string): string {
  return WEEKDAYS[parseIso(s).getDay()] ?? "";
}

export function dayLabel(s: string): string {
  const d = parseIso(s);
  return `${WEEKDAYS[d.getDay()] ?? ""} ${d.getDate()}`;
}

export function monthLabel(s: string): string {
  const d = parseIso(s);
  return `${MONTHS[d.getMonth()] ?? ""} ${d.getFullYear()}`;
}

export function formatMinutes(seconds: number): string {
  return `${Math.round(seconds / 60)} min`;
}
