// Recipes: photos first, a search and a few filters. The list arrives whole from Rust, with
// what suits the user already decided; here it is only narrowed down.
import { useMemo, useState } from "react";
import { api } from "../../ipc/api";
import type { FoodState } from "../../ipc/bindings/FoodState";
import type { RecipeCard } from "../../ipc/bindings/RecipeCard";
import type { OnHand } from "../../ipc/bindings/food/OnHand";
import { foodApi } from "../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../shared/bits";
import { useLoad } from "../../shared/useLoad";
import type { CookTarget } from "./CookLayer";
import { DishCard } from "./DishCard";
import { kcalText, MOMENTS, plain, proteinText } from "./labels";
import { OnHandPanel } from "./OnHandPanel";
import { DishesTab } from "./dishes/DishesTab";
import { DishLayer, type DishStart } from "./dishes/DishEditor";
import { ProposeLayer } from "./dishes/ProposeLayer";
import { FoodsTab } from "./foods/FoodsTab";
import { PrepTab } from "./prep/PrepTab";
import { RecipeLayer } from "./RecipeLayer";
import { ReviewLayer } from "./ReviewLayer";
import { listText } from "./toolLabels";

const PAGE = 60;
const QUICK_MIN = 15;

type Extra = { id: string; label: string; is: (r: RecipeCard) => boolean };
const EXTRAS: Extra[] = [
  { id: "quick", label: `${QUICK_MIN} minutos o menos`, is: (r) => r.minutes <= QUICK_MIN },
  { id: "favorite", label: "Preferidas", is: (r) => r.preference === "favorite" },
  { id: "video", label: "Con vídeo", is: (r) => r.has_video },
];
/** Out of the gallery unless they are asked for: it is the way to get them back. */
const HIDDEN: Extra[] = [
  { id: "disliked", label: "Descartadas", is: (r) => r.preference === "dislike" },
  { id: "blocked", label: "No encajan contigo", is: (r) => r.suitability === "blocked" },
];

/** Favourites first, then by the tastes of the user and, among equals, the ones with a photo. */
const rank = (r: RecipeCard) => (r.preference === "favorite" ? 0 : 2 * (2 - r.taste) + (r.photo ? 0 : 1));

type Tab = "recipes" | "dishes" | "foods" | "prep";
const TABS: { id: Tab; label: string }[] = [
  { id: "recipes", label: "Recetas" },
  { id: "dishes", label: "Mis platos" },
  { id: "foods", label: "Alimentos" },
  { id: "prep", label: "Cocinar para varios días" },
];

type Props = { state: FoodState; today: string; onCook: (t: CookTarget) => void; onOpenWeek: () => void; onOpenCredits: () => void };

export function RecipesScreen(props: Props) {
  const [tab, setTab] = useState<Tab>("recipes");
  const [dish, setDish] = useState<DishStart>();
  const [proposing, setProposing] = useState(false);
  const [creating, setCreating] = useState(false);
  /** Changes when a dish is saved, to read the list again. */
  const [version, setVersion] = useState(0);
  const meals = props.state.settings?.meals ?? [];
  return (
    <main className="page page-pad food-page">
      <header className="page-head">
        <h1>Recetas</h1>
        <div className="row">
          {tab === "dishes" && (
            <>
              <button type="button" className="btn" onClick={() => setProposing(true)}>
                Proponme un plato
              </button>
              <button type="button" className="btn" onClick={() => setDish({ kind: "new" })}>
                Nuevo plato
              </button>
            </>
          )}
          {tab === "foods" && (
            <button type="button" className="btn" onClick={() => setCreating(true)}>
              Nuevo alimento
            </button>
          )}
        </div>
      </header>
      <div className="find">
        <Picks label="Qué ver" value={tab} onChange={setTab} options={TABS} />
      </div>
      {tab === "recipes" && (
        <Gallery
          {...props}
          onAdapt={(id) => {
            setTab("dishes");
            setDish({ kind: "recipe", id });
          }}
        />
      )}
      {tab === "dishes" && <DishesTab version={version} onOpen={setDish} onPropose={() => setProposing(true)} />}
      {tab === "foods" && <FoodsTab today={props.today} creating={creating} onCreating={setCreating} />}
      {tab === "prep" && <PrepTab today={props.today} onOpenWeek={props.onOpenWeek} />}
      {proposing && (
        <ProposeLayer
          meals={meals}
          onClose={() => setProposing(false)}
          onOpen={(d) => {
            setProposing(false);
            setDish({ kind: "draft", name: d.name, draft: d.draft });
          }}
        />
      )}
      {dish && (
        <DishLayer
          start={dish}
          today={props.today}
          meals={meals}
          onClose={() => setDish(undefined)}
          onChanged={() => setVersion((v) => v + 1)}
          onCook={props.onCook}
          onOpenWeek={props.onOpenWeek}
        />
      )}
    </main>
  );
}

function Gallery(props: Props & { onAdapt: (recipeId: string) => void }) {
  const { data, error, reload } = useLoad(api.listRecipes);
  const { data: reviews, reload: reloadReviews } = useLoad(api.listIngredientReviews);
  const [text, setText] = useState("");
  const [moment, setMoment] = useState<string>();
  const [extra, setExtra] = useState<string>();
  const [shown, setShown] = useState(PAGE);
  const [open, setOpen] = useState<string>();
  const [reviewing, setReviewing] = useState(false);
  const hand = useLoad(foodApi.getOnHand);
  const [chosenHand, setChosenHand] = useState<OnHand>();
  const [withHand, setWithHand] = useState(false);
  const picking = useAct();
  const onHand = chosenHand ?? hand.data;
  const uses = useMemo(() => new Map(onHand?.recipes.map((r) => [r.id, r])), [onHand]);
  const sorting = withHand && uses.size > 0;

  const all = useMemo(() => [...(data ?? [])].sort((a, b) => rank(a) - rank(b)), [data]);
  const kinds = MOMENTS.find((m) => m.id === moment)?.kinds;
  const chosen = [...EXTRAS, ...HIDDEN].find((x) => x.id === extra);
  const hidden = HIDDEN.some((x) => x.id === extra);
  const wanted = plain(text.trim());
  const matching = all.filter(
    (r) =>
      (!sorting || uses.has(r.id)) &&
      (!kinds || kinds.includes(r.kind)) &&
      (chosen ? chosen.is(r) : true) &&
      (hidden || !HIDDEN.some((x) => x.is(r))) &&
      (!wanted || plain(r.name).includes(wanted) || r.ingredients.some((i) => plain(i).includes(wanted))),
  );
  /** What uses the most and needs the least goes first; among equals, the usual order. */
  const byUse = (a: RecipeCard, b: RecipeCard) => {
    const [x, y] = [uses.get(a.id)!, uses.get(b.id)!];
    return y.uses.length - x.uses.length || x.missing.length - y.missing.length;
  };
  const list = sorting ? [...matching].sort(byUse) : matching;
  /** With the chosen ingredients, what each recipe uses of them and what is missing. */
  const note = (r: RecipeCard) => {
    const u = sorting ? uses.get(r.id) : undefined;
    if (!u) return `${r.minutes} min, ${kcalText(r.energy_kcal)}, ${proteinText(r.protein_g)}`;
    const names = (all: string[]) => listText(all.map((x) => x.toLowerCase()));
    return `Lleva ${names(u.uses)}. ${u.missing.length === 0 ? "No te falta nada." : `Te falta ${names(u.missing)}.`}`;
  };
  const waiting = all.filter((r) => r.suitability === "needs_review").length;
  /** Also the ones of the meals that are not a recipe. */
  const pending = reviews?.length ?? 0;
  const filter = (pressed: boolean, label: string, onClick: () => void) => (
    <button
      key={label}
      type="button"
      aria-pressed={pressed}
      onClick={() => {
        setShown(PAGE);
        onClick();
      }}
    >
      {label}
    </button>
  );

  return (
    <>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {(waiting > 0 || pending > 0) && (
        <div className="banner banner-warn confirm" role="status">
          <p>
            {waiting > 0
              ? `${waiting === 1 ? "Hay 1 receta esperando" : `Hay ${waiting} recetas esperando`} a que confirmes sus ingredientes.`
              : `Queda${pending === 1 ? "" : "n"} ${pending} ${pending === 1 ? "ingrediente" : "ingredientes"} por confirmar.`}
          </p>
          <button type="button" className="btn" onClick={() => setReviewing(true)}>
            Revisar ingredientes
          </button>
        </div>
      )}
      <div className="dish-filters">
        <input
          type="search"
          aria-label="Buscar receta o ingrediente"
          placeholder="Buscar receta o ingrediente"
          value={text}
          onChange={(e) => {
            setShown(PAGE);
            setText(e.target.value);
          }}
        />
        <div role="group" aria-label="Momento del día">
          {MOMENTS.map((m) => filter(moment === m.id, m.label, () => setMoment(moment === m.id ? undefined : m.id)))}
        </div>
        <div role="group" aria-label="Más filtros">
          {filter(withHand, "Con lo que tengo", () => setWithHand(!withHand))}
          {[...EXTRAS, ...HIDDEN.filter((x) => all.some(x.is))].map((x) => filter(extra === x.id, x.label, () => setExtra(extra === x.id ? undefined : x.id)))}
        </div>
      </div>
      {withHand && <Problem text={picking.error ?? hand.error} />}
      {withHand && onHand && <OnHandPanel onHand={onHand} busy={picking.busy} onChange={(ids) => void picking.act(() => foodApi.setOnHand(ids), setChosenHand)} />}
      {!data && !error && <p className="loading">Cargando…</p>}
      {data && (
        <>
          <p className="muted" aria-live="polite">
            {list.length === 0 ? "Ninguna receta con ese filtro." : list.length === 1 ? "1 receta" : `${list.length} recetas`}
          </p>
          <ul className="dishes">
            {list.slice(0, shown).map((r) => (
              <li key={r.id}>
                <DishCard
                  name={r.name}
                  photo={r.photo}
                  note={note(r)}
                  tag={r.suitability === "blocked" ? "No encaja contigo" : r.preference === "favorite" ? "Preferida" : r.suitability === "needs_review" ? "Por confirmar" : undefined}
                  onClick={() => setOpen(r.id)}
                />
              </li>
            ))}
          </ul>
          {list.length > shown && (
            <button type="button" className="btn dish-more" onClick={() => setShown(shown + PAGE)}>
              Ver más recetas
            </button>
          )}
        </>
      )}
      {open && (
        <RecipeLayer
          key={open}
          recipeId={open}
          today={props.today}
          meals={props.state.settings?.meals ?? []}
          onClose={() => setOpen(undefined)}
          onChanged={reload}
          onCook={props.onCook}
          onReview={() => setReviewing(true)}
          onAdapt={(id) => {
            setOpen(undefined);
            props.onAdapt(id);
          }}
          onOpenWeek={props.onOpenWeek}
          onOpenCredits={props.onOpenCredits}
        />
      )}
      {reviewing && (
        <ReviewLayer
          onClose={() => setReviewing(false)}
          onDone={() => {
            setReviewing(false);
            setOpen(undefined);
            reload();
            reloadReviews();
          }}
        />
      )}
    </>
  );
}
