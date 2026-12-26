// The rest of the daily targets and what a day with training adds. All of them are optional and
// none is suggested: the reference values say who gives them.
import { useState } from "react";
import type { ExtraTarget } from "../../../ipc/bindings/food/ExtraTarget";
import type { FoodTargets } from "../../../ipc/bindings/food/FoodTargets";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { roundText } from "../labels";

type Key = Exclude<keyof ExtraTarget, "micronutrients">;
const FIELDS: { id: Key; label: string; hint?: string }[] = [
  { id: "carbs_g", label: "Hidratos" },
  { id: "fat_g", label: "Grasa" },
  { id: "fiber_g", label: "Fibra", hint: "Referencia para adultos: 25 g (EFSA, 2010)" },
  { id: "vegetables_g", label: "Verdura", hint: "Fruta y verdura, juntas: al menos 400 g (OMS)" },
  { id: "fruit_g", label: "Fruta" },
];

export function MoreTargets({ onChanged }: { onChanged: () => void }) {
  const { data, error } = useLoad(foodApi.getTargets);
  const [fresh, setFresh] = useState<FoodTargets>();
  const t = fresh ?? data;
  const saved = (x: FoodTargets) => {
    setFresh(x);
    onChanged();
  };
  return (
    <>
      <Problem text={error} />
      {t && <Extra key={JSON.stringify(t.extra)} targets={t} onSaved={saved} />}
      {t && <Training key={JSON.stringify(t.training)} targets={t} onSaved={saved} />}
    </>
  );
}

type PartProps = { targets: FoodTargets; onSaved: (t: FoodTargets) => void };

function Extra({ targets: t, onSaved }: PartProps) {
  const [extra, setExtra] = useState(t.extra);
  const { busy, error, act } = useAct();
  const micro = extra.micronutrients;
  const left = t.nutrients.filter((n) => !micro.some((m) => m.code === n.code));
  const count = FIELDS.filter((f) => t.extra[f.id] !== null).length + t.extra.micronutrients.length;
  // What the three macronutrients add up to next to the energy, when they are far apart.
  const macros = t.macros_kcal !== null && t.energy_kcal !== null ? t.macros_kcal - t.energy_kcal : null;
  return (
    <Fold summary={count > 0 ? `Otros objetivos (${count})` : "Añadir otros objetivos"}>
      <form
        className="mini-form"
        aria-label="Otros objetivos"
        onSubmit={(e) => {
          e.preventDefault();
          void act(() => foodApi.saveExtraTargets(extra), onSaved);
        }}
      >
        <p>Todos son opcionales. En blanco, no se compara nada. Hidratos y grasa vienen calculados de tu energía y tu proteína. Un cambio vale desde hoy.</p>
        <div className="pair">
          {FIELDS.map((f) => (
            <AmountField key={f.id} label={f.label} unit="g" hint={f.hint} value={extra[f.id]} onChange={(n) => setExtra({ ...extra, [f.id]: n })} />
          ))}
        </div>
        {macros !== null && Math.abs(macros) >= 100 && (
          <p>
            Con lo guardado, proteína, hidratos y grasa suman {roundText(t.macros_kcal!)} kcal y tu objetivo es de {roundText(t.energy_kcal!)}.
          </p>
        )}
        {micro.map((m) => {
          const n = t.nutrients.find((x) => x.code === m.code);
          return (
            <div key={m.code} className="row">
              <AmountField
                label={n?.name ?? m.code}
                unit={n?.unit}
                value={m.amount > 0 ? m.amount : null}
                onChange={(amount) => setExtra({ ...extra, micronutrients: micro.map((x) => (x.code === m.code ? { ...x, amount: amount ?? 0 } : x)) })}
              />
              <button type="button" className="link-btn" aria-label={`Quitar ${n?.name ?? m.code}`} onClick={() => setExtra({ ...extra, micronutrients: micro.filter((x) => x.code !== m.code) })}>
                ×
              </button>
            </div>
          );
        })}
        {left.length > 0 && (
          <label>
            Añadir una vitamina o un mineral
            <select value="" onChange={(e) => e.target.value && setExtra({ ...extra, micronutrients: [...micro, { code: e.target.value, amount: 0 }] })}>
              <option value="">Elegir…</option>
              {left.map((n) => (
                <option key={n.code} value={n.code}>
                  {n.name}
                </option>
              ))}
            </select>
            <small>La app no propone cantidades: escribe la que te haya dado tu profesional.</small>
          </label>
        )}
        <Problem text={error} />
        <button type="submit" className="btn btn-primary" disabled={busy || micro.some((m) => m.amount <= 0)}>
          Guardar objetivos
        </button>
      </form>
    </Fold>
  );
}

function Training({ targets: t, onSaved }: PartProps) {
  const [on, setOn] = useState(t.training !== null);
  const [energy, setEnergy] = useState(t.training?.energy_kcal ?? null);
  const [carbs, setCarbs] = useState(t.training?.carbs_g ?? null);
  const { busy, error, act } = useAct();
  const save = (training: FoodTargets["training"]) => void act(() => foodApi.saveRules(training, t.variety), onSaved);
  return (
    <Fold summary={t.training ? "Los días que entrenas suman" : "Días que entrenas"}>
      <form
        className="mini-form"
        aria-label="Días que entrenas"
        onSubmit={(e) => {
          e.preventDefault();
          save({ energy_kcal: energy, carbs_g: carbs });
        }}
      >
        <label className="wk-check">
          <input
            type="checkbox"
            checked={on}
            disabled={busy}
            onChange={(e) => {
              setOn(e.target.checked);
              if (!e.target.checked && t.training) save(null);
            }}
          />
          Comer más los días con sesión en Cuerpo
        </label>
        {on && (
          <>
            <div className="pair">
              <AmountField label="Energía de más" unit="kcal" value={energy} onChange={setEnergy} />
              <AmountField label="Hidratos de más" unit="g" value={carbs} onChange={setCarbs} />
            </div>
            <p className="muted small">Pon una o las dos. La app no propone cuánto. Una sesión saltada no cuenta, y tu objetivo guardado no cambia.</p>
          </>
        )}
        <Problem text={error} />
        {on && (
          <button type="submit" className="btn btn-primary" disabled={busy || (!energy && !carbs)}>
            Guardar
          </button>
        )}
      </form>
    </Fold>
  );
}
