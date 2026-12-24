// Recipes: photos first, a search and a few filters. The list arrives whole from Rust, with
// what suits the user already decided; here it is only narrowed down.
import { useMemo, useState } from "react";
import { api } from "../../ipc/api";
import type { FoodState } from "../../ipc/bindings/FoodState";
import type { RecipeCard } from "../../ipc/bindings/RecipeCard";
import { useLoad } from "../../shared/useLoad";
import type { CookTarget } from "./CookLayer";
import { DishCard } from "./DishCard";
import { kcalText, MOMENTS, plain, proteinText } from "./labels";
import { RecipeLayer } from "./RecipeLayer";
import { ReviewLayer } from "./ReviewLayer";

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

/** Favourites first, then the ones with a photo; the rest as they come. */
const rank = (r: RecipeCard) => (r.preference === "favorite" ? 0 : r.photo ? 1 : 2);

export function RecipesScreen(props: { state: FoodState; today: string; onCook: (t: CookTarget) => void; onOpenWeek: () => void; onOpenCredits: () => void }) {
  const { data, error, reload } = useLoad(api.listRecipes);
  const { data: reviews, reload: reloadReviews } = useLoad(api.listIngredientReviews);
  const [text, setText] = useState("");
  const [moment, setMoment] = useState<string>();
  const [extra, setExtra] = useState<string>();
  const [shown, setShown] = useState(PAGE);
  const [open, setOpen] = useState<string>();
  const [reviewing, setReviewing] = useState(false);

  const all = useMemo(() => [...(data ?? [])].sort((a, b) => rank(a) - rank(b)), [data]);
  const kinds = MOMENTS.find((m) => m.id === moment)?.kinds;
  const chosen = [...EXTRAS, ...HIDDEN].find((x) => x.id === extra);
  const hidden = HIDDEN.some((x) => x.id === extra);
  const wanted = plain(text.trim());
  const list = all.filter(
    (r) =>
      (!kinds || kinds.includes(r.kind)) &&
      (chosen ? chosen.is(r) : true) &&
      (hidden || !HIDDEN.some((x) => x.is(r))) &&
      (!wanted || plain(r.name).includes(wanted) || r.ingredients.some((i) => plain(i).includes(wanted))),
  );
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
    <main className="page page-pad food-page">
      <header className="page-head">
        <h1>Recetas</h1>
      </header>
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
              : `Queda${pending === 1 ? "" : "n"} ${pending} ${pending === 1 ? "ingrediente" : "ingredientes"} de tus comidas por confirmar.`}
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
          {[...EXTRAS, ...HIDDEN.filter((x) => all.some(x.is))].map((x) => filter(extra === x.id, x.label, () => setExtra(extra === x.id ? undefined : x.id)))}
        </div>
      </div>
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
                  note={`${r.minutes} min, ${kcalText(r.energy_kcal)}, ${proteinText(r.protein_g)}`}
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
    </main>
  );
}
