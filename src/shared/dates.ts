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

/** "18:05" from minutes since midnight; the end of the day reads "24:00". */
export function hourText(min: number): string {
  return `${pad(Math.floor(min / 60))}:${pad(min % 60)}`;
}

/** Minutes since midnight of "18:05"; null while the field is incomplete. */
export function parseHour(s: string): number | null {
  const m = /^(\d{2}):(\d{2})/.exec(s);
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
}

/** "1 h 30 min", "45 min", "2 h". */
export function durationText(min: number): string {
  const h = Math.floor(min / 60);
  const m = min % 60;
  return [h > 0 && `${h} h`, (m > 0 || h === 0) && `${m} min`].filter(Boolean).join(" ");
}

/** "Semana del 7 al 13 de diciembre", naming both months when it crosses one. */
export function weekTitle(monday: string): string {
  const a = parseIso(monday);
  const b = parseIso(addDays(monday, 6));
  const month = (d: Date) => MONTHS[d.getMonth()] ?? "";
  return `Semana del ${a.getDate()}${a.getMonth() === b.getMonth() ? "" : ` de ${month(a)}`} al ${b.getDate()} de ${month(b)}`;
}
