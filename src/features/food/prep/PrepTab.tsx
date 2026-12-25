// Cocinar para varios días: what to cook at once for the meals to come, what is already made
// and how to keep it. The advice is only what the official sheets say.
import { useCallback, useState } from "react";
import type { CookingTask } from "../../../ipc/bindings/food/CookingTask";
import type { KeepingGuide } from "../../../ipc/bindings/food/KeepingGuide";
import type { KeepingSheet } from "../../../ipc/bindings/food/KeepingSheet";
import type { Storage } from "../../../ipc/bindings/food/Storage";
import { foodApi } from "../../../ipc/foodApi";
import { EmptyState } from "../../../app/EmptyState";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { addDays, dayLabel } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { FoodLayer } from "../foods/FoodLayer";
import { roundText } from "../labels";
import { countText, METHODS, PLACES, shortDate } from "../toolLabels";
import { PreparedList } from "./PreparedList";

const SPANS = [2, 3, 4, 7];

export function PrepTab(props: { today: string; onOpenWeek: () => void }) {
  const { today } = props;
  const [days, setDays] = useState(3);
  const plan = useLoad(useCallback(() => foodApi.getCookingPlan(today, addDays(today, days - 1)), [today, days]));
  const guide = useLoad(foodApi.getKeepingGuide);
  const pantry = useLoad(foodApi.getPantry);
  const [open, setOpen] = useState<string>();
  const p = plan.data;
  return (
    <>
      <div className="find">
        <Picks label="Para cuántos días" value={days} onChange={setDays} options={SPANS.map((n) => ({ id: n, label: n === 7 ? "Una semana" : `${n} días` }))} />
      </div>
      <Problem text={plan.error ?? guide.error ?? pantry.error} />
      {!p && !plan.error && <p className="loading">Cargando…</p>}
      {p && p.tasks.length === 0 && (
        <EmptyState title="Nada que cocinar para esos días" action={{ label: "Ver la semana", onClick: props.onOpenWeek }}>
          Aquí se junta lo que llevan tus comidas pendientes: el arroz de tres comidas sale como una sola tarea.
        </EmptyState>
      )}
      {p && p.tasks.length > 0 && (
        <section aria-label="Qué cocinar">
          <h2>Qué cocinar</h2>
          <p>
            Para {countText(p.meals, "comida", "comidas")} pendientes, de hoy al {dayLabel(p.to)}.{p.minutes > 0 && ` Unos ${p.minutes} minutos`}
            {p.minutes > 0 && p.without_minutes > 0 && `, sin contar ${countText(p.without_minutes, "alimento", "alimentos")} sin tiempo escrito`}
            {p.minutes > 0 && "."}
          </p>
          <ul className="rows tasks">
            {p.tasks.map((t) => (
              <Task key={`${t.food_id}-${t.method}`} task={t} today={today} sheet={guide.data?.sheets.find((s) => s.id === t.sheet_id)} guide={guide.data} onFood={() => setOpen(t.food_id)} onSaved={pantry.reload} />
            ))}
          </ul>
        </section>
      )}
      {pantry.data && pantry.data.prepared.length > 0 && (
        <section aria-label="Ya preparado">
          <h2>Ya preparado</h2>
          <PreparedList prepared={pantry.data.prepared} guide={guide.data} onChanged={pantry.reload} />
        </section>
      )}
      {guide.data && <Guide guide={guide.data} />}
      {open && (
        <FoodLayer
          foodId={open}
          today={today}
          onClose={() => setOpen(undefined)}
          onChanged={plan.reload}
        />
      )}
    </>
  );
}

function weightText(t: CookingTask): string {
  const cooked = t.cooked_g === null ? undefined : `${t.cooked_partial ? "al menos " : ""}${roundText(t.cooked_g)} g ya cocinado`;
  const raw = t.raw_g === null ? undefined : `${t.raw_partial ? "al menos " : ""}${roundText(t.raw_g)} g en crudo`;
  return [cooked, raw].filter(Boolean).join(", ") || "sin peso conocido";
}

function Task(props: { task: CookingTask; today: string; sheet: KeepingSheet | undefined; guide: KeepingGuide | undefined; onFood: () => void; onSaved: () => void }) {
  const { task: t } = props;
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  return (
    <li>
      <div className="row-line">
        <span>
          <b>
            {METHODS[t.method]} {t.name.toLowerCase()}
          </b>
          {weightText(t)}
        </span>
        <div className="row">
          <button type="button" className="btn-text" aria-label={t.minutes === null ? `Escribir los minutos de ${t.name}` : `Cambiar los minutos de ${t.name}`} onClick={props.onFood}>
            {t.minutes === null ? "Sin minutos" : `${t.minutes} min`}
          </button>
          {!saving && (
            <button
              type="button"
              className="btn"
              aria-label={`Guardar ${t.name} como preparado`}
              onClick={() => {
                setSaved(false);
                setSaving(true);
              }}
            >
              Ya está hecho
            </button>
          )}
        </div>
      </div>
      {saved && <p role="status">Guardado en «Ya preparado» y en En casa.</p>}
      {saving && (
        <SavePrepared
          {...props}
          onClose={(done) => {
            setSaving(false);
            setSaved(done);
            if (done) props.onSaved();
          }}
        />
      )}
      <Fold summary={`Para ${countText(t.uses.length, "comida", "comidas")}`}>
        <ul>
          {t.uses.map((u) => (
            <li key={u.meal_id}>
              {dayLabel(u.date)}, {u.slot_name.toLowerCase()}: {u.meal_name}
              {u.cooked_g !== null ? `, ${roundText(u.cooked_g)} g` : u.raw_g !== null ? `, ${roundText(u.raw_g)} g en crudo` : ""}
            </li>
          ))}
        </ul>
        {props.sheet && props.guide && <Keeping sheet={props.sheet} guide={props.guide} />}
      </Fold>
    </li>
  );
}

function SavePrepared(props: { task: CookingTask; today: string; sheet: KeepingSheet | undefined; guide: KeepingGuide | undefined; onClose: (saved: boolean) => void }) {
  const { task: t, today } = props;
  const [grams, setGrams] = useState<number | null>(t.cooked_g === null ? null : Math.round(t.cooked_g));
  const [date, setDate] = useState(today);
  const [place, setPlace] = useState<Storage>("fridge");
  const [until, setUntil] = useState("");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      aria-label={`Guardar ${t.name}`}
      onSubmit={(e) => {
        e.preventDefault();
        if (grams === null) return;
        void act(
          () => foodApi.savePrepared({ food_id: t.food_id, name: t.name, method: t.method, cooked_on: date, quantity_g: grams, storage: place, use_by: until || null, note: null, sheet_id: t.sheet_id }, today),
          () => props.onClose(true),
        );
      }}
    >
      <div className="pair">
        <AmountField label="Cuánto ha salido" unit="g" value={grams} onChange={setGrams} />
        <label>
          Cocinado el
          <input type="date" max={today} value={date} required onChange={(e) => setDate(e.target.value)} />
        </label>
        <label>
          Dónde
          <select value={place} onChange={(e) => setPlace(e.target.value as Storage)}>
            {(Object.keys(PLACES) as Storage[]).map((s) => (
              <option key={s} value={s}>
                {PLACES[s]}
              </option>
            ))}
          </select>
        </label>
        <label>
          Gastar antes del, si quieres
          <input type="date" min={date} value={until} onChange={(e) => setUntil(e.target.value)} />
        </label>
      </div>
      {props.sheet && props.guide && <Keeping sheet={props.sheet} guide={props.guide} />}
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || !grams || !date}>
          Guardar
        </button>
        <button type="button" className="btn-text" onClick={() => props.onClose(false)}>
          Cancelar
        </button>
      </div>
    </form>
  );
}

/** What the official sheet says of this food, with who says it. */
export function Keeping({ sheet: s, guide }: { sheet: KeepingSheet; guide: KeepingGuide }) {
  return (
    <div className="keeping">
      <p>
        <b>{s.title}.</b> Nevera: {s.fridge ?? "la fuente no da un número de días"}. Congelador: {s.freezer ?? "la fuente no da un plazo"}.
      </p>
      {s.handling.map((h) => (
        <p key={h}>{h}</p>
      ))}
      <SourceLine id={s.source_id} guide={guide} />
    </div>
  );
}

function SourceLine({ id, guide }: { id: string; guide: KeepingGuide }) {
  const s = guide.sources.find((x) => x.id === id);
  const { error, act } = useAct();
  if (!s) return null;
  return (
    <p className="muted small">
      {s.publisher}:{" "}
      <button type="button" className="link-text" onClick={() => void act(() => foodApi.openKeepingSource(s.id))}>
        {s.name}
      </button>
      . Consultada el {shortDate(s.retrieved_on)}. {error}
    </p>
  );
}

function Guide({ guide: g }: { guide: KeepingGuide }) {
  return (
    <Fold summary="Enfriar, guardar y recalentar">
      <p>
        {g.fridge} {g.freezer}
      </p>
      {g.conditions_from.map((id) => (
        <SourceLine key={id} id={id} guide={g} />
      ))}
      <ul>
        {g.rules.map((r) => (
          <li key={r.text}>
            {r.text}
            <SourceLine id={r.source_id} guide={g} />
          </li>
        ))}
      </ul>
      <p className="muted small">La app no calcula caducidades. No pruebes la comida para saber si está bien: las bacterias peligrosas no se ven, no huelen ni cambian el sabor. Ante la duda, tírala.</p>
    </Fold>
  );
}
