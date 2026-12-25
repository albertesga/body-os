// Changes the amounts of a dish towards something. What comes out is a proposal: every amount
// before and after, and nothing changes until it is accepted.
import { useCallback, useState } from "react";
import type { DishAdjustment } from "../../../ipc/bindings/food/DishAdjustment";
import type { DishProposal } from "../../../ipc/bindings/food/DishProposal";
import type { FoodSums } from "../../../ipc/bindings/food/FoodSums";
import type { MealDraft } from "../../../ipc/bindings/food/MealDraft";
import type { ProposedLine } from "../../../ipc/bindings/food/ProposedLine";
import type { MealTime } from "../../../ipc/bindings/MealTime";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { useLoad } from "../../../shared/useLoad";
import { portionLabelEs } from "../foods/portionLabel";
import { roundText } from "../labels";
import { fineText, GAPS, METRICS, sumText } from "../toolLabels";

/** A proposal is for the dish as it was when it was asked for: with another one, accepting it would undo what has changed since. */
function useProposal(draft: MealDraft) {
  const [made, setMade] = useState<{ draft: MealDraft; proposal: DishProposal }>();
  const { busy, error, act } = useAct();
  return {
    proposal: made?.draft === draft ? made.proposal : undefined,
    ask: (a: DishAdjustment) =>
      void act(
        () => foodApi.adjustDish(draft, a),
        (proposal) => setMade({ draft, proposal }),
      ),
    close: () => setMade(undefined),
    busy,
    error,
  };
}

export function Adjust(props: { draft: MealDraft; meals: MealTime[]; onAccept: (d: MealDraft) => void }) {
  const { proposal, ask, close, busy, error } = useProposal(props.draft);
  return (
    <section aria-label="Ajustar las cantidades">
      <h2>Ajustar las cantidades</h2>
      <Problem text={error} />
      {proposal ? (
        <Proposal
          proposal={proposal}
          onAccept={(d) => {
            close();
            props.onAccept(d);
          }}
          onClose={close}
        />
      ) : (
        <>
          <p className="muted">Los ingredientes con candado no cambian.</p>
          <div className="row">
            {props.meals.map((m, slot) => (
              <button key={`${slot}-${m.name}`} type="button" className="btn" disabled={busy} onClick={() => ask({ kind: "meal", slot })}>
                Para {m.name.toLowerCase()}
              </button>
            ))}
            <button type="button" className="btn" disabled={busy} onClick={() => ask({ kind: "more_protein" })}>
              Más proteína
            </button>
            <button type="button" className="btn" disabled={busy} onClick={() => ask({ kind: "more_fiber" })}>
              Más fibra
            </button>
            <button type="button" className="btn" disabled={busy} onClick={() => ask({ kind: "less_energy" })}>
              Menos energía
            </button>
          </div>
        </>
      )}
    </section>
  );
}

const measure = (l: ProposedLine) => (l.unit === "portion" ? ` × ${portionLabelEs(l.portion ?? "ración")}` : ` ${l.unit}`);
const totals = (s: FoodSums) => `${sumText(s.energy_kcal, "kcal")}, ${sumText(s.protein_g, "g")} de proteína y ${sumText(s.fiber_g, "g")} de fibra por ración`;

export function Proposal(props: { proposal: DishProposal; onAccept: (d: MealDraft) => void; onClose: () => void }) {
  const { proposal: p } = props;
  const { draft } = p;
  return (
    <div className="proposal" role="group" aria-label="Propuesta">
      {draft ? (
        <table className="bars-table">
          <thead>
            <tr>
              <th scope="col">Ingrediente</th>
              <th scope="col">Antes</th>
              <th scope="col">Después</th>
            </tr>
          </thead>
          <tbody>
            {p.lines.map((l, i) => (
              <tr key={i} data-changed={l.change === "same" ? undefined : ""}>
                <th scope="row">
                  {l.name}
                  {l.previous_name && ` en lugar de ${l.previous_name}`}
                  {l.locked && " (con candado)"}
                </th>
                <td>
                  {fineText(l.before)}
                  {measure(l)}
                </td>
                <td>{l.change === "same" ? "igual" : `${fineText(l.after)}${measure(l)}`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p>
          <b>No se puede con estos ingredientes.</b>
        </p>
      )}
      {p.reasons.map((r) => (
        <p key={r}>{r}</p>
      ))}
      {p.gaps.length > 0 && (
        <ul aria-label="Lo que no se alcanza">
          {p.gaps.map((g) => {
            const m = METRICS[GAPS[g.metric]];
            return (
              <li key={g.metric}>
                {m.label}: {roundText(g.actual)} de {roundText(g.target)} {m.unit}
              </li>
            );
          })}
        </ul>
      )}
      {draft && p.after && (
        <p>
          Antes: {totals(p.before)}. Después: {totals(p.after)}.
        </p>
      )}
      <div className="row">
        {draft && (
          <button type="button" className="btn btn-primary" onClick={() => props.onAccept(draft)}>
            Usar estas cantidades
          </button>
        )}
        <button type="button" className="btn-text" onClick={props.onClose}>
          {draft ? "Dejarlo como estaba" : "Entendido"}
        </button>
      </div>
    </div>
  );
}

const signed = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 0, signDisplay: "exceptZero" });
/** How the serving changes. */
const change = (kcal: number | null, protein: number | null) =>
  kcal === null || protein === null ? "No se sabe cuánto cambia la ración" : `La ración cambia ${signed.format(kcal)} kcal y ${signed.format(protein)} g de proteína`;

/** Foods that can take the place of one, with their amount. */
export function Swap(props: { draft: MealDraft; at: number; name: string; onAccept: (d: MealDraft) => void; onClose: () => void }) {
  const { draft, at } = props;
  const { data, error: loadError } = useLoad(useCallback(() => foodApi.listDishSwaps(draft, at), [draft, at]));
  const { proposal, ask, close, busy, error } = useProposal(draft);
  return (
    <section aria-label={`Cambiar ${props.name}`} className="swap">
      <h2>¿Qué pones en lugar de {props.name}?</h2>
      <Problem text={error ?? loadError} />
      {proposal ? (
        <Proposal proposal={proposal} onAccept={props.onAccept} onClose={close} />
      ) : (
        <>
          {!data && !loadError && <p className="muted">Buscando…</p>}
          {data?.length === 0 && <p>No hay ninguno parecido que puedas comer. Puedes quitarlo y añadir otro.</p>}
          <ul className="rows">
            {data?.map((o) => (
              <li key={o.food_id}>
                <button type="button" disabled={busy} onClick={() => ask({ kind: "swap", position: at, food_id: o.food_id, amount: o.amount })}>
                  <b>{o.name}</b>
                  <span>
                    {fineText(o.amount)} {o.unit}. {change(o.energy_kcal, o.protein_g)}
                  </span>
                  {o.at_home && <em>En casa</em>}
                </button>
              </li>
            ))}
          </ul>
          <button type="button" className="btn-text" onClick={props.onClose}>
            Dejar {props.name}
          </button>
        </>
      )}
    </section>
  );
}
