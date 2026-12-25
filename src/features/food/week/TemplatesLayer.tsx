// Templates: the meals of a day or of a week under a name, to use them again. Only the empty
// meals are filled unless the user asks for more.
import { useState } from "react";
import type { FoodTemplate } from "../../../ipc/bindings/food/FoodTemplate";
import type { TemplateKind } from "../../../ipc/bindings/food/TemplateKind";
import type { UsedTemplate } from "../../../ipc/bindings/food/UsedTemplate";
import type { MealTime } from "../../../ipc/bindings/MealTime";
import { api } from "../../../ipc/api";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { addDays, dayLabel, weekdayName, weekTitle } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Chip } from "../../onboarding/steps";
import { servingsText } from "../labels";
import { countText } from "../toolLabels";

const MAX_WEEKS = 12;
const WEEK = [0, 1, 2, 3, 4, 5, 6];
/** Any Monday, only for the names of the days. */
const A_MONDAY = "2026-12-07";
const NAMES = WEEK.map((i) => weekdayName(addDays(A_MONDAY, i)));

const usedText = (r: UsedTemplate) => {
  const put = r.created + r.replaced;
  const kept = r.kept > 0 ? ` ${r.kept === 1 ? "1 ya estaba puesta y se queda" : `${r.kept} ya estaban puestas y se quedan`}.` : "";
  return `${put === 0 ? "No ha quedado ninguna comida nueva." : `${countText(put, "comida puesta", "comidas puestas")}.`}${kept}`;
};

export function TemplatesLayer(props: { monday: string; today: string; onClose: () => void; onChanged: () => void }) {
  const loaded = useLoad(foodApi.listTemplates);
  const food = useLoad(api.getFoodState);
  const [fresh, setFresh] = useState<FoodTemplate[]>();
  const [using, setUsing] = useState<number>();
  const [removing, setRemoving] = useState<number>();
  const [used, setUsed] = useState<UsedTemplate>();
  const { busy, error, act } = useAct();
  const list = fresh ?? loaded.data;
  return (
    <Layer label="Plantillas" onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <h1>Plantillas</h1>
        <p className="lead">{weekTitle(props.monday)}</p>
        <Problem text={error ?? loaded.error} />
        {used && (
          <div className="banner" role="status">
            <p>{usedText(used)}</p>
            {used.warnings.map((w) => (
              <p key={w}>{w}</p>
            ))}
          </div>
        )}
        {list?.length === 0 && <p>Todavía no hay ninguna. Guarda las comidas de un día o de esta semana y vuelve a ponerlas cuando quieras.</p>}
        <ul className="rows" aria-label="Tus plantillas">
          {list?.map((t) => (
            <li key={t.id}>
              <div className="row-line">
                <span>
                  <b>{t.name}</b>
                  {t.kind === "day" ? "Un día" : "Una semana"}, {countText(t.meals.length, "comida", "comidas")}
                </span>
                {using !== t.id && (
                  <div className="row">
                    <button
                      type="button"
                      className="btn"
                      aria-label={`Usar ${t.name}`}
                      onClick={() => {
                        setUsing(t.id);
                        setUsed(undefined);
                      }}
                    >
                      Usar
                    </button>
                    {removing === t.id ? (
                      <button type="button" className="btn-text" disabled={busy} aria-label={`Sí, borrar ${t.name}`} onClick={() => void act(() => foodApi.deleteTemplate(t.id), setFresh)}>
                        Sí, borrar
                      </button>
                    ) : (
                      <button type="button" className="btn-text" aria-label={`Borrar ${t.name}`} onClick={() => setRemoving(t.id)}>
                        Borrar
                      </button>
                    )}
                  </div>
                )}
              </div>
              {removing === t.id && <p className="muted">Las comidas que ya puso siguen en la Semana.</p>}
              {using === t.id ? (
                <UseForm
                  template={t}
                  {...props}
                  onClose={() => setUsing(undefined)}
                  onUsed={(r) => {
                    setUsing(undefined);
                    setUsed(r);
                    props.onChanged();
                  }}
                />
              ) : (
                <Meals template={t} meals={food.data?.settings?.meals ?? []} />
              )}
            </li>
          ))}
        </ul>
        {list && <SaveForm monday={props.monday} today={props.today} onSaved={setFresh} />}
      </div>
    </Layer>
  );
}

function Meals({ template: t, meals }: { template: FoodTemplate; meals: MealTime[] }) {
  return (
    <Fold summary="Qué lleva">
      <ul>
        {t.meals.map((m, i) => (
          <li key={i}>
            {[t.kind === "week" && NAMES[m.weekday], meals[m.slot]?.name.toLowerCase()].filter(Boolean).join(", ")}: {m.name}, {servingsText(m.servings)}
          </li>
        ))}
      </ul>
    </Fold>
  );
}

function UseForm(props: { template: FoodTemplate; monday: string; today: string; onUsed: (r: UsedTemplate) => void; onClose: () => void }) {
  const { template: t, monday } = props;
  const [weeks, setWeeks] = useState(1);
  const [on, setOn] = useState<number[]>([]);
  const [replace, setReplace] = useState(false);
  const { busy, error, act } = useAct();
  const day = t.kind === "day";
  return (
    <form
      className="mini-form"
      aria-label={`Usar ${t.name}`}
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => foodApi.useTemplate({ id: t.id, date: monday, weeks, weekdays: day ? on : null, replace }, props.today), props.onUsed);
      }}
    >
      {day && (
        <div className="chips" role="group" aria-label="Días de la semana">
          {WEEK.map((i) => (
            <Chip key={i} pressed={on.includes(i)} onClick={() => setOn(on.includes(i) ? on.filter((x) => x !== i) : [...on, i].sort())}>
              {NAMES[i]}
            </Chip>
          ))}
        </div>
      )}
      <label>
        Cuántas semanas, desde esta
        <select value={weeks} onChange={(e) => setWeeks(Number(e.target.value))}>
          {Array.from({ length: MAX_WEEKS }, (_, i) => i + 1).map((n) => (
            <option key={n} value={n}>
              {countText(n, "semana", "semanas")}
            </option>
          ))}
        </select>
      </label>
      <label className="wk-check">
        <input type="checkbox" checked={replace} onChange={(e) => setReplace(e.target.checked)} />
        Cambiar también las comidas pendientes que ya haya
      </label>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || (day && on.length === 0)}>
          Ponerla
        </button>
        <button type="button" className="btn-text" onClick={props.onClose}>
          Cancelar
        </button>
      </div>
    </form>
  );
}

function SaveForm(props: { monday: string; today: string; onSaved: (all: FoodTemplate[]) => void }) {
  const { monday, today } = props;
  const [name, setName] = useState("");
  const [kind, setKind] = useState<TemplateKind>("week");
  const [date, setDate] = useState(today >= monday && today <= addDays(monday, 6) ? today : monday);
  const [saved, setSaved] = useState<string>();
  const { busy, error, act } = useAct();
  return (
    <section aria-label="Guardar una plantilla">
      <h2>Guardar una nueva</h2>
      <form
        className="mini-form"
        aria-label="Guardar una plantilla"
        onSubmit={(e) => {
          e.preventDefault();
          void act(
            () => foodApi.saveTemplate({ name: name.trim(), kind, date: kind === "week" ? monday : date }),
            (all) => {
              setSaved(name.trim());
              setName("");
              props.onSaved(all);
            },
          );
        }}
      >
        <Picks
          label="Qué guardar"
          value={kind}
          onChange={setKind}
          options={[
            { id: "week", label: "Esta semana" },
            { id: "day", label: "Un día" },
          ]}
        />
        <div className="pair">
          {kind === "day" && (
            <label>
              Qué día
              <select value={date} onChange={(e) => setDate(e.target.value)}>
                {WEEK.map((i) => addDays(monday, i)).map((d) => (
                  <option key={d} value={d}>
                    {dayLabel(d)}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            Nombre
            <input value={name} maxLength={80} placeholder={kind === "week" ? "Semana de volumen" : "Día de descanso"} onChange={(e) => setName(e.target.value)} />
          </label>
        </div>
        <Problem text={error} />
        {saved && <p role="status">«{saved}» guardada.</p>}
        <button type="submit" className="btn" disabled={busy || !name.trim()}>
          Guardar plantilla
        </button>
      </form>
    </section>
  );
}
