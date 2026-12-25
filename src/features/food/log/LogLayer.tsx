// Apuntar algo: foods, a recipe, a dish or a planned meal that was not eaten as planned. It has
// already been eaten, so an allergen is warned about and never forbidden.
import { useCallback, useState } from "react";
import { api } from "../../../ipc/api";
import type { FoodLogDraft } from "../../../ipc/bindings/food/FoodLogDraft";
import type { LogDraftOf } from "../../../ipc/bindings/food/LogDraftOf";
import type { LoggedFood } from "../../../ipc/bindings/food/LoggedFood";
import type { LogItemInput } from "../../../ipc/bindings/food/LogItemInput";
import type { LogWhat } from "../../../ipc/bindings/food/LogWhat";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { hourText, parseHour } from "../../../shared/dates";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { DraftLines, Sums } from "../dishes/DraftLines";
import { emptyDraft, useDraft } from "../dishes/draft";
import { kcalText, plain, roundText } from "../labels";
import { useSoon } from "../useSoon";

export type LogStart = { kind: "pick" } | { kind: "planned"; meal_id: number } | { kind: "log"; log_id: number };
type Kind = "foods" | "recipe" | "dish";

const now = () => {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
};
const TITLES = { pick: "Apuntar algo", planned: "Lo que has comido", log: "Corregir lo apuntado" } as const;

export function LogLayer(props: { start: LogStart; today: string; /** The day being looked at. */ date?: string; onClose: () => void; onLogged: (l: LoggedFood) => void }) {
  const { start } = props;
  const [kind, setKind] = useState<Kind>("foods");
  const [picked, setPicked] = useState<LogDraftOf>();
  const of: LogDraftOf | undefined = start.kind === "pick" ? picked : start;
  return (
    <Layer label={TITLES[start.kind]} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <h1>{TITLES[start.kind]}</h1>
        {start.kind === "pick" && (
          <Picks
            label="Qué has comido"
            value={kind}
            onChange={(k: Kind) => {
              setKind(k);
              setPicked(undefined);
            }}
            options={[
              { id: "foods", label: "Alimentos" },
              { id: "recipe", label: "Una receta" },
              { id: "dish", label: "Un plato mío" },
            ]}
          />
        )}
        {of ? (
          <FromDraft key={JSON.stringify(of)} of={of} {...props} onOther={start.kind === "pick" ? () => setPicked(undefined) : undefined} />
        ) : kind === "foods" ? (
          <LogForm key="foods" what={{ kind: "foods" }} first={NOTHING} {...props} />
        ) : (
          <Choose key={kind} kind={kind} onPick={setPicked} />
        )}
      </div>
    </Layer>
  );
}

const NOTHING: FoodLogDraft = {
  name: "",
  date: null,
  start_min: null,
  estimated: false,
  servings: null,
  draft: emptyDraft(),
  links: [],
  planned: [],
  from_plan: false,
  evaluation: {
    lines: [],
    per_serving: {
      energy_kcal: { value: 0, missing: [] },
      protein_g: { value: 0, missing: [] },
      carbs_g: { value: 0, missing: [] },
      fat_g: { value: 0, missing: [] },
      fiber_g: { value: 0, missing: [] },
    },
  },
};

type Row = { key: string; name: string; note: string; of: LogDraftOf };
const recipes = async (): Promise<Row[]> => (await api.listRecipes()).map((r) => ({ key: r.id, name: r.name, note: `${kcalText(r.energy_kcal)} por ración`, of: { kind: "recipe", recipe_id: r.id } }));
const dishes = async (): Promise<Row[]> =>
  (await foodApi.listDishes()).filter((d) => !d.archived).map((d) => ({ key: String(d.id), name: d.name, note: `${kcalText(d.energy_kcal)} por ración`, of: { kind: "dish", dish_id: d.id } }));
const SHOWN = 12;

function Choose({ kind, onPick }: { kind: "recipe" | "dish"; onPick: (of: LogDraftOf) => void }) {
  const { data, error } = useLoad(kind === "recipe" ? recipes : dishes);
  const [text, setText] = useState("");
  const wanted = plain(text.trim());
  const found = data?.filter((r) => plain(r.name).includes(wanted)) ?? [];
  const label = kind === "recipe" ? "Buscar una receta" : "Buscar en mis platos";
  return (
    <>
      <div className="find">
        <input type="search" aria-label={label} placeholder={label} value={text} onChange={(e) => setText(e.target.value)} />
      </div>
      <Problem text={error} />
      {!data && !error && <p className="loading">Cargando…</p>}
      {data?.length === 0 && <p>{kind === "dish" ? "Todavía no tienes platos tuyos. Se hacen en Recetas." : "No hay recetas."}</p>}
      {data && data.length > 0 && found.length === 0 && <p>Nada con ese nombre.</p>}
      <ul className="rows" aria-label="Para apuntar">
        {found.slice(0, SHOWN).map((r) => (
          <li key={r.key}>
            <button type="button" onClick={() => onPick(r.of)}>
              <b>{r.name}</b>
              <span>{r.note}</span>
            </button>
          </li>
        ))}
      </ul>
      {found.length > SHOWN && <p className="muted">Hay {found.length - SHOWN} más. Escribe parte del nombre.</p>}
    </>
  );
}

type FormProps = { today: string; date?: string; onLogged: (l: LoggedFood) => void };

function FromDraft(props: FormProps & { of: LogDraftOf; onOther?: () => void }) {
  const { of } = props;
  const { data, error } = useLoad(useCallback(() => foodApi.getLogDraft(of, null), [of]));
  if (!data) return error ? <Problem text={error} /> : <p className="loading">Cargando…</p>;
  return <LogForm {...props} what={of} first={data} />;
}

/** The figures of the same thing with other servings. */
function useServings(of: LogWhat | LogDraftOf, first: FoodLogDraft, servings: number | null) {
  const soon = useSoon(servings);
  const same = of.kind === "foods" || soon === null || soon <= 0 || soon === first.servings;
  return useLoad(useCallback(() => (same ? Promise.resolve(first) : foodApi.getLogDraft(of, soon)), [same, first, of, soon]));
}

function LogForm(props: FormProps & { what: LogWhat | LogDraftOf; first: FoodLogDraft; onOther?: () => void }) {
  const { what, first, today } = props;
  const [date, setDate] = useState(first.date ?? props.date ?? today);
  const [hour, setHour] = useState(hourText(first.start_min ?? now()));
  const [estimated, setEstimated] = useState(first.estimated);
  const [servings, setServings] = useState(first.servings);
  const [name, setName] = useState("");
  const [note, setNote] = useState("");
  /** The ingredients being changed, from the servings they had then. */
  const [changing, setChanging] = useState<FoodLogDraft | undefined>(what.kind === "foods" ? first : undefined);
  const [items, setItems] = useState<LogItemInput[]>([]);
  const scaled = useServings(what, first, servings);
  const shown = scaled.data ?? first;
  const { busy, error, act, setError } = useAct();

  const save = () => {
    const start_min = parseHour(hour);
    if (start_min === null) return setError("Escribe la hora.");
    if (changing && items.length === 0) return setError("Añade al menos un alimento.");
    const changed = changing ? items : null;
    // With its own ingredients the servings only say what it is compared with.
    const said = what.kind === "log" && (changed || servings === first.servings) ? null : servings;
    void act(
      () =>
        what.kind === "log"
          ? foodApi.correctLog(what.log_id, { date, start_min, estimated, servings: said, items: changed, note: note.trim() || null }, today)
          : foodApi.logFood({ what, date, start_min, estimated, servings: said, items: changed, name: what.kind === "foods" ? name.trim() || null : null, note: note.trim() || null }, today),
      props.onLogged,
    );
  };
  return (
    <form
      className="mini-form log-form"
      aria-label={first.name || "Alimentos"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      {first.name && (
        <div className="row">
          <h2>{first.name}</h2>
          {props.onOther && (
            <button type="button" className="btn-text" onClick={props.onOther}>
              Elegir otra cosa
            </button>
          )}
        </div>
      )}
      {!changing && servings !== null && <AmountField label="Raciones que has comido" value={servings} onChange={(n) => n !== null && n > 0 && setServings(n)} />}
      {changing ? (
        <Changed key={JSON.stringify(changing.draft)} start={changing} onItems={setItems} />
      ) : (
        <>
          <Problem text={scaled.error} />
          <Allergens evaluation={shown} />
          <Sums evaluation={shown.evaluation} label="Lo que has comido" />
          <button
            type="button"
            className="btn"
            onClick={() => {
              setItems(shown.draft.ingredients.map((ingredient, i) => ({ ingredient, planned: shown.links[i] ?? null })));
              setChanging(shown);
            }}
          >
            Cambiar ingredientes
          </button>
        </>
      )}
      {changing && what.kind !== "foods" && (
        <button type="button" className="btn-text" onClick={() => setChanging(undefined)}>
          Dejarlo como estaba
        </button>
      )}
      <div className="pair">
        <label>
          Día
          <input type="date" max={today} value={date} disabled={first.from_plan} onChange={(e) => setDate(e.target.value)} />
        </label>
        <label>
          Hora
          <input type="time" value={hour} onChange={(e) => setHour(e.target.value)} />
        </label>
      </div>
      <Picks
        label="Cómo sabes la cantidad"
        value={estimated ? "eye" : "weighed"}
        onChange={(x) => setEstimated(x === "eye")}
        options={[
          { id: "weighed", label: "Pesado" },
          { id: "eye", label: "A ojo" },
        ]}
      />
      {what.kind === "foods" && (
        <label>
          Cómo se llama, si quieres
          <input value={name} maxLength={120} placeholder="Merienda en la oficina" onChange={(e) => setName(e.target.value)} />
        </label>
      )}
      <label>
        Nota, si quieres
        <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} />
      </label>
      {what.kind === "log" && <p className="muted small">El registro anterior se conserva como anulado y deja de contar.</p>}
      <footer className="save-bar">
        <Problem text={error} />
        <button type="submit" className="btn btn-primary btn-xl" disabled={busy || !date}>
          {what.kind === "log" ? "Guardar el cambio" : "Apuntarlo"}
        </button>
      </footer>
    </form>
  );
}

/** What it carries that the user does not eat. */
function Allergens({ evaluation: d }: { evaluation: Pick<FoodLogDraft, "evaluation"> }) {
  const no = d.evaluation.lines.filter((l) => l.blocked);
  if (no.length === 0) return null;
  return (
    <p className="banner banner-warn" role="note">
      {no.map((l) => `${l.name}: ${l.blocked!.charAt(0).toLowerCase()}${l.blocked!.slice(1)}`).join(". ")}. Puedes apuntarlo igual.
    </p>
  );
}

function Changed({ start, onItems }: { start: FoodLogDraft; onItems: (all: LogItemInput[]) => void }) {
  const { draft, setDraft, evaluation, error } = useDraft(start.draft, start.evaluation);
  const [links, setLinks] = useState(start.links);
  const put = (ingredients: typeof draft.ingredients, to: (number | null)[]) => {
    setDraft({ ...draft, ingredients });
    setLinks(to);
    onItems(ingredients.map((ingredient, i) => ({ ingredient, planned: to[i] ?? null })));
  };
  return (
    <>
      <Problem text={error} />
      {evaluation && <Allergens evaluation={{ evaluation }} />}
      <DraftLines
        any
        ingredients={draft.ingredients}
        evaluation={evaluation}
        onChange={(all) => put(all, all.length > links.length ? [...links, null] : links)}
        onRemove={(at) =>
          put(
            draft.ingredients.filter((_, i) => i !== at),
            links.filter((_, i) => i !== at),
          )
        }
        extra={(at, line) => {
          const was = start.planned[links[at] ?? -1];
          return was && Math.abs(was.amount - line.amount) >= 1 ? (
            <small>
              Eran {roundText(was.amount)} {was.unit}
            </small>
          ) : null;
        }}
      />
      {draft.ingredients.length > 0 && <Sums evaluation={evaluation} label="Lo que has comido" />}
    </>
  );
}
