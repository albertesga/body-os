import { addDays, weekStart } from "./dates";

/** Previous, current and next week. */
export function WeekNav(props: { monday: string; today: string; onChange: (monday: string) => void }) {
  const { monday, onChange } = props;
  return (
    <>
      <button type="button" className="btn btn-ghost" aria-label="Semana anterior" onClick={() => onChange(addDays(monday, -7))}>
        ‹
      </button>
      <button type="button" className="btn btn-ghost" onClick={() => onChange(weekStart(props.today))}>
        Esta semana
      </button>
      <button type="button" className="btn btn-ghost" aria-label="Semana siguiente" onClick={() => onChange(addDays(monday, 7))}>
        ›
      </button>
    </>
  );
}
