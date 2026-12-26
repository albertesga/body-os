// One day whole: what was eaten and when, what is pending, and the amounts against the target of
// that day. What is weighed, by eye and only planned is told apart with words.
import { useCallback, useState } from "react";
import type { EatenFood } from "../../../ipc/bindings/food/EatenFood";
import type { EatenGroup } from "../../../ipc/bindings/food/EatenGroup";
import type { EatenMeal } from "../../../ipc/bindings/food/EatenMeal";
import type { FoodDayDetail } from "../../../ipc/bindings/food/FoodDayDetail";
import type { FoodNoteInput } from "../../../ipc/bindings/food/FoodNoteInput";
import type { NutrientDay } from "../../../ipc/bindings/food/NutrientDay";
import type { TrainingExtra } from "../../../ipc/bindings/food/TrainingExtra";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { capitalize } from "../../../shared/capitalize";
import { dayLabel, hourText } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { differenceText, eatenText, plannedText } from "../dayAmount";
import { kcalText, roundText } from "../labels";
import { LogLayer, type LogStart } from "../log/LogLayer";
import { loggedText } from "../log/MealLogLayer";
import { countText, fineText, listText, METRICS } from "../toolLabels";

const GROUPS: Record<EatenGroup, string> = { vegetables: "Verdura", fruit: "Fruta", carbs: "Cereales, pan y tubérculos", legumes: "Legumbres", protein: "Alimentos con proteína", fats: "Aceites y grasas" };

/** "200 kcal y 40 g de hidratos más, por tu entreno". */
export const trainingText = (t: TrainingExtra) =>
  `${listText([t.energy_kcal !== null && `${roundText(t.energy_kcal)} kcal`, t.carbs_g !== null && `${roundText(t.carbs_g)} g de hidratos`].filter((x) => x !== false))} más, por tu entreno`;

export function DayLayer(props: { date: string; today: string; onClose: () => void; onChanged: () => void }) {
  const { date, today } = props;
  const { data, error, reload } = useLoad(useCallback(() => foodApi.getDayDetail(date), [date]));
  const [log, setLog] = useState<LogStart>();
  const [said, setSaid] = useState<string>();
  const changed = () => {
    reload();
    props.onChanged();
  };
  return (
    <Layer label={capitalize(dayLabel(date))} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <div className="row spread">
          <h1>{capitalize(dayLabel(date))}</h1>
          {date <= today && (
            <button type="button" className="btn" onClick={() => setLog({ kind: "pick" })}>
              Apuntar algo
            </button>
          )}
        </div>
        <Problem text={error} />
        {said && (
          <p className="banner banner-ok" role="status">
            {said}
          </p>
        )}
        {!data && !error && <p className="loading">Cargando…</p>}
        {data && <Detail day={data} past={date <= today} onCorrect={(log_id) => setLog({ kind: "log", log_id })} onChanged={changed} />}
      </div>
      {log && (
        <LogLayer
          start={log}
          today={today}
          date={date}
          onClose={() => setLog(undefined)}
          onLogged={(l) => {
            setLog(undefined);
            setSaid(loggedText(l));
            changed();
          }}
        />
      )}
    </Layer>
  );
}

function Detail(props: { day: FoodDayDetail; past: boolean; onCorrect: (id: number) => void; onChanged: () => void }) {
  const { day: d } = props;
  const parts = d.energy_parts.filter((p) => p.energy_kcal !== null);
  return (
    <>
      {d.open_meals.length > 0 && (
        <p className="banner" role="note">
          {props.past ? "Día incompleto. Sin apuntar ni saltar" : "Pendiente"}: {listText(d.open_meals.map((m) => m.toLowerCase()))}.
        </p>
      )}
      <section aria-label="Frente a tu objetivo">
        <h2>Frente a tu objetivo</h2>
        {d.training && <p>Este día lleva {trainingText(d.training)}.</p>}
        <ul className="rows">
          {d.amounts.map(({ metric, amount }) => {
            const { label, unit } = METRICS[metric];
            const difference = differenceText(amount, unit);
            return (
              <li key={metric} className="row-line">
                <span>
                  <b>{label}</b>
                  Comido: {eatenText(amount, unit)}. Planificado: {plannedText(amount, unit)}.{difference && ` ${capitalize(difference)}.`}
                </span>
              </li>
            );
          })}
        </ul>
        {parts.length > 0 && (
          <p>
            De lo comido, la energía viene de:{" "}
            {listText(parts.map((p) => `${METRICS[p.metric].label.toLowerCase()} ${p.partial ? "al menos " : ""}${kcalText(p.energy_kcal)}${p.pct === null ? "" : ` (${roundText(p.pct)} %)`}`))}.
          </p>
        )}
        {d.groups.length > 0 && <p>Por grupos: {listText(d.groups.map((g) => `${GROUPS[g.group].toLowerCase()} ${roundText(g.grams)} g`))}.{d.groups_without > 0 && ` Sin contar ${countText(d.groups_without, "alimento medido", "alimentos medidos")} en ml.`}</p>}
      </section>
      <section aria-label="Lo que has comido">
        <h2>Lo que has comido</h2>
        {d.eaten.length === 0 && <p>Nada apuntado.</p>}
        <ul className="rows">
          {d.eaten.map((e) => (
            <Eaten key={e.log_id} eaten={e} onCorrect={() => props.onCorrect(e.log_id)} onChanged={props.onChanged} />
          ))}
        </ul>
      </section>
      <section aria-label="Notas del día">
        <h2>Notas del día</h2>
        {d.notes.map((n, i) => (
          <p key={i}>{n.text}</p>
        ))}
        <NoteForm label="Añadir una nota" to={{ log_id: null, date: d.date }} onSaved={props.onChanged} />
      </section>
      {d.nutrients.length > 0 && <Nutrients list={d.nutrients} />}
    </>
  );
}

function changeText(f: EatenFood): string | null {
  const was = f.planned_quantity === null ? "" : `${roundText(f.planned_quantity)} ${f.unit}`;
  if (f.change === "quantity") return `eran ${was}`;
  if (f.change === "replaced") return `en vez de ${[was, f.planned_name].filter(Boolean).join(" de ")}`;
  if (f.change === "added") return "añadido";
  if (f.change === "removed") return "quitado";
  return null;
}

function Eaten(props: { eaten: EatenMeal; onCorrect: () => void; onChanged: () => void }) {
  const { eaten: e } = props;
  const [asking, setAsking] = useState(false);
  const { busy, error, act } = useAct();
  return (
    <li>
      <div className="row-line">
        <span>
          <b>{e.name}</b>
          {[hourText(e.start_min), e.slot_name?.toLowerCase(), `${e.energy_partial ? "al menos " : ""}${kcalText(e.energy_kcal)}`, e.estimated ? "a ojo" : "pesado", e.meal_id === null && "fuera del plan"].filter(Boolean).join(", ")}
        </span>
        <div className="row">
          <button type="button" className="btn-text" aria-label={`Corregir ${e.name}`} onClick={props.onCorrect}>
            Corregir
          </button>
          <button
            type="button"
            className="btn-text"
            disabled={busy}
            aria-label={asking ? `Sí, anular ${e.name}` : `Anular ${e.name}`}
            onClick={() => (asking ? void act(() => foodApi.voidLog(e.log_id), props.onChanged) : setAsking(true))}
          >
            {asking ? "Sí, anular" : "Anular"}
          </button>
        </div>
      </div>
      {asking && <p className="muted">Deja de contar, pero se conserva como anulado.{e.meal_id !== null && " La comida del plan vuelve a estar pendiente."}</p>}
      <Problem text={error} />
      {e.notes.map((n, i) => (
        <p key={i}>{n.text}</p>
      ))}
      <Fold summary="Qué llevaba">
        <ul>
          {e.foods.map((f, i) => {
            const change = changeText(f);
            return (
              <li key={i}>
                {f.name}
                {f.change !== "removed" && `: ${roundText(f.quantity)} ${f.unit}`}
                {change && ` (${change})`}
              </li>
            );
          })}
        </ul>
        <NoteForm label="Añadir una nota a esta comida" to={{ log_id: e.log_id, date: null }} onSaved={props.onChanged} />
      </Fold>
    </li>
  );
}

function NoteForm(props: { label: string; to: Omit<FoodNoteInput, "text">; onSaved: () => void }) {
  const [text, setText] = useState("");
  const { busy, error, act } = useAct();
  return (
    <form
      className="dish-form"
      aria-label={props.label}
      onSubmit={(e) => {
        e.preventDefault();
        void act(
          () => foodApi.addNote({ ...props.to, text: text.trim() }),
          () => {
            setText("");
            props.onSaved();
          },
        );
      }}
    >
      <label>
        {props.label}
        <input value={text} maxLength={500} onChange={(e) => setText(e.target.value)} />
      </label>
      <button type="submit" className="btn" disabled={busy || !text.trim()}>
        Guardar
      </button>
      <Problem text={error} />
    </form>
  );
}

/** An amount with foods without the value is a minimum, never a lack. */
export function nutrientText(n: NutrientDay): string {
  if (n.value === null || n.foods_with_data === 0) return "sin datos";
  const all = n.foods_with_data >= n.foods;
  return `${all ? "" : "al menos "}${fineText(n.value)} ${n.unit}${all ? "" : `, dato de ${n.foods_with_data} de ${n.foods} alimentos`}`;
}

function Nutrients({ list }: { list: NutrientDay[] }) {
  const aimed = list.filter((n) => n.target !== null);
  const rest = list.filter((n) => n.target === null);
  return (
    <section aria-label="Vitaminas y minerales">
      <h2>Vitaminas y minerales</h2>
      {aimed.length > 0 && (
        <ul className="rows">
          {aimed.map((n) => (
            <li key={n.code} className="row-line">
              <span>
                <b>{n.name}</b>
                {nutrientText(n)}
              </span>
              <em>
                Objetivo: {fineText(n.target!)} {n.unit}
              </em>
            </li>
          ))}
        </ul>
      )}
      <Fold summary={aimed.length > 0 ? "Los demás, sin objetivo" : "Ver las cantidades"}>
        <table className="bars-table">
          <tbody>
            {rest.map((n) => (
              <tr key={n.code}>
                <th scope="row">{n.name}</th>
                <td>{nutrientText(n)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="muted small">Un dato que falta no es una carencia: muchos alimentos no traen todos sus micronutrientes.</p>
      </Fold>
    </section>
  );
}
