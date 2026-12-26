// Door of every food screen: its setup the first time, and what is going on when the module
// cannot be used yet. The rest of the app never waits for it.
import { useState, type ReactNode } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { FoodState } from "../../ipc/bindings/FoodState";
import { useLoad } from "../../shared/useLoad";
import { EmptyState } from "../../app/EmptyState";
import { createMeals } from "./createMeals";
import { FoodSetup, SetupPage } from "./FoodSetup";
import { filledText } from "./labels";
import { ReviewLayer } from "./ReviewLayer";
import { useFoodState } from "./useFoodState";

export function FoodGate(props: { title: string; today: string; onOpenWeek: () => void; children: (state: FoodState) => ReactNode }) {
  const food = useFoodState();
  const [fresh, setFresh] = useState(false);
  const s = food.data;
  const page = (body: ReactNode) => (
    <main className="page page-pad">
      <header className="page-head">
        <h1>{props.title}</h1>
      </header>
      {body}
    </main>
  );
  if (!s)
    return food.error ? (
      page(
        <p className="banner banner-error" role="alert">
          {food.error}
        </p>,
      )
    ) : (
      <p className="loading">Cargando…</p>
    );
  if (s.status === "unavailable" || s.status === "adults_only")
    return page(<EmptyState title={s.status === "unavailable" ? "Comida no se puede abrir" : "Comida es solo para adultos"}>{s.message}</EmptyState>);
  if (s.status === "needs_setup")
    return (
      <FoodSetup
        state={s}
        onDone={(adopted) => {
          setFresh(!adopted);
          food.reload();
        }}
      />
    );
  if (s.data === "preparing")
    return page(
      <div role="status">
        <EmptyState title="Estamos preparando los alimentos">Solo pasa la primera vez y suele tardar unos segundos. Puedes usar el resto de la app mientras tanto.</EmptyState>
      </div>,
    );
  if (s.data === "failed") return page(<EmptyState title="No se han podido preparar los alimentos">Cierra Plan OS y vuelve a abrirlo para intentarlo otra vez. El resto de la app funciona.</EmptyState>);
  if (fresh) return <FirstMeals today={props.today} onOpenWeek={props.onOpenWeek} onLater={() => setFresh(false)} />;
  return props.children(s);
}

/** What comes after the setup: confirm the ingredients, if it is needed, and fill the week. */
function FirstMeals(props: { today: string; onOpenWeek: () => void; onLater: () => void }) {
  const reviews = useLoad(api.listIngredientReviews);
  const [reviewed, setReviewed] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const pending = reviewed ? 0 : (reviews.data?.length ?? 0);

  const create = async () => {
    setBusy(true);
    setError(undefined);
    try {
      const r = await createMeals(props.today);
      if (r.created > 0) return props.onOpenWeek();
      setError(filledText(r));
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  if (!reviews.data && !reviews.error) return <p className="loading">Cargando…</p>;
  return (
    <>
      <SetupPage
        step={pending > 0 ? "review" : "create"}
        title={pending > 0 ? "Un momento antes de cocinar" : "¿Llenamos tu semana?"}
        photo="greek-salad-chickpeas.jpg"
        lead={
          pending > 0
            ? "Solo usamos ingredientes que hayas comprobado tú. Es una lista; si algún día añades una alergia, te volveremos a preguntar por los que dependen de la marca."
            : "Ponemos una receta en cada comida, con las cantidades para tu objetivo. Luego puedes cambiar lo que quieras."
        }
        near
        onSubmit={() => (pending > 0 ? setReviewing(true) : void create())}
        footer={
          <>
            <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
              {pending > 0 ? "Revisar ingredientes" : busy ? "Creando…" : "Crear mis comidas"}
            </button>
            <button type="button" className="btn-text" disabled={busy} onClick={props.onLater}>
              Ahora no
            </button>
          </>
        }
      >
        {(error ?? reviews.error) && (
          <p className="banner banner-error" role="alert">
            {error ?? reviews.error}
          </p>
        )}
      </SetupPage>
      {reviewing && (
        <ReviewLayer
          onClose={() => setReviewing(false)}
          onDone={() => {
            setReviewing(false);
            setReviewed(true);
          }}
        />
      )}
    </>
  );
}
