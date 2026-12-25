// The data of the apps that came before Plan OS, when they are on this computer and their
// module is not set up yet: one button brings what there is of both.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import { listText } from "../food/toolLabels";

type Source = { app: string; adopt: () => Promise<unknown> };
const SOURCES = {
  food: { app: "Food OS", adopt: api.adoptFoodData },
  learn: { app: "Learn OS", adopt: api.adoptLearnData },
} satisfies Record<string, Source>;

export function BringData(props: { food: boolean; learn: boolean; onBrought: (apps: string) => void }) {
  const [busy, setBusy] = useState(false);
  const [problems, setProblems] = useState<string[]>([]);
  /** Already here, though the screen has not read it again yet. */
  const [brought, setBrought] = useState<string[]>([]);
  const sources = [...(props.food ? [SOURCES.food] : []), ...(props.learn ? [SOURCES.learn] : [])].filter((s) => !brought.includes(s.app));
  const names = listText(sources.map((s) => s.app));

  const bring = async () => {
    setBusy(true);
    setProblems([]);
    const [done, failed]: [string[], string[]] = [[], []];
    // Each copy stands on its own: a damaged one does not keep the other out.
    for (const s of sources) {
      try {
        await s.adopt();
        done.push(s.app);
      } catch (e) {
        failed.push(`${s.app}: ${errorMessage(e)}`);
      }
    }
    setProblems(failed);
    setBrought([...brought, ...done]);
    setBusy(false);
    if (done.length > 0) props.onBrought(listText([...brought, ...done]));
  };
  if (sources.length === 0) return null;
  return (
    <section className="bring bring-today" aria-label={`Datos de ${names}`}>
      <div>
        <h2>Tus datos de {names} están en este ordenador</h2>
        <p>Los copiamos para que sigas donde estabas. {sources.length > 1 ? "Las otras apps se quedan como están." : `${names} se queda como está.`}</p>
        {problems.map((p) => (
          <p key={p} className="banner banner-error" role="alert">
            {p}
          </p>
        ))}
      </div>
      <button type="button" className="btn btn-on btn-xl" disabled={busy} onClick={() => void bring()}>
        {busy ? "Copiando…" : "Traer mis datos"}
      </button>
    </section>
  );
}
