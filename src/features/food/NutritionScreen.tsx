// Nutrition: the week against the daily target, and the target itself. It shows amounts and
// differences; it never says whether a day was good or bad.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { FoodState } from "../../ipc/bindings/FoodState";
import type { FoodTarget } from "../../ipc/bindings/FoodTarget";
import { weekStart, weekTitle } from "../../shared/dates";
import { useLoad } from "../../shared/useLoad";
import { WeekNav } from "../../shared/WeekNav";
import { GOALS, kcalText, proteinText, roundText } from "./labels";
import { NOT_MEDICAL, TargetFields } from "./SetupFields";
import { typed, useTarget } from "./setupForm";
import { WeekBars } from "./WeekBars";

const targetText = (t: Pick<FoodTarget, "energy_kcal" | "protein_g">) => `${kcalText(t.energy_kcal)} y ${proteinText(t.protein_g)}`;

export function NutritionScreen(props: { state: FoodState; today: string }) {
  const { today, state } = props;
  const [monday, setMonday] = useState(weekStart(today));
  const { data, error: loadError, reload } = useLoad(useCallback(() => api.getNutritionWeek(monday), [monday]));
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const week = data?.week_start === monday ? data : undefined;
  const again = week?.recalculation;

  const save = async (energy: number, protein: number) => {
    setBusy(true);
    setError(undefined);
    try {
      await api.saveFoodTarget(energy, protein);
      setEditing(false);
      reload();
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  return (
    <main className="page page-pad food-page">
      <header className="page-head">
        <div>
          <h1>Nutrición</h1>
          <p className="lead">{weekTitle(monday)}</p>
        </div>
        <div className="row">
          <WeekNav monday={monday} today={today} onChange={setMonday} />
        </div>
      </header>
      {(error ?? loadError) && (
        <p className="banner banner-error" role="alert">
          {error ?? loadError}
        </p>
      )}
      {again && (
        <div className="banner banner-warn confirm" role="status">
          <p>
            Tu perfil o tu objetivo han cambiado. Ahora tienes {targetText(again.before)}; con los datos de hoy saldrían {roundText(again.after.energy_kcal)} kcal y {roundText(again.after.protein_g)} g de proteína.
            {again.after.warnings.map((w) => ` ${w}`)}
          </p>
          <button type="button" className="btn" disabled={busy} onClick={() => void save(again.after.energy_kcal, again.after.protein_g)}>
            Usar el nuevo
          </button>
        </div>
      )}
      {!week && !loadError && <p className="loading">Cargando…</p>}
      {week && (
        <div className="bars-pair">
          <WeekBars title="Energía, en kcal" unit="kcal" today={today} days={week.days.map((d) => ({ date: d.date, amount: d.energy_kcal }))} />
          <WeekBars title="Proteína, en gramos" unit="g" today={today} days={week.days.map((d) => ({ date: d.date, amount: d.protein_g }))} />
        </div>
      )}
      {week && (
        <section aria-label="Tu objetivo diario" className="target-now">
          <h2>Tu objetivo diario</h2>
          {editing ? (
            <TargetForm state={state} target={week.target} busy={busy} onSave={save} onClose={() => setEditing(false)} />
          ) : (
            <>
              <p className="lead">
                {week.target ? targetText(week.target) : "Todavía no tienes objetivo"}.{state.settings && ` Elegiste «${GOALS[state.settings.goal].label}».`}
              </p>
              <p className="muted small">{NOT_MEDICAL}</p>
              <button type="button" className="btn" onClick={() => setEditing(true)}>
                Cambiar objetivo
              </button>
            </>
          )}
        </section>
      )}
    </main>
  );
}

function TargetForm(props: { state: FoodState; target: FoodTarget | null; busy: boolean; onSave: (energy: number, protein: number) => void; onClose: () => void }) {
  const settings = props.state.settings;
  const [form, setForm] = useState({
    goal: settings?.goal ?? null,
    activity: settings?.activity_level ?? null,
    kcal: typed(props.target?.energy_kcal),
    protein: typed(props.target?.protein_g),
  });
  const target = useTarget(form);
  return (
    <form
      aria-label="Cambiar objetivo"
      onSubmit={(e) => {
        e.preventDefault();
        if (target.energy !== null && target.protein !== null) props.onSave(target.energy, target.protein);
      }}
    >
      <TargetFields form={form} target={target} onChange={(p) => setForm((f) => ({ ...f, ...p }))} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={props.busy || target.energy === null}>
          Guardar
        </button>
        <button type="button" className="btn-text" onClick={props.onClose}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
