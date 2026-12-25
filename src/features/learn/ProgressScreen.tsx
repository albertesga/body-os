// Avance: time, what is remembered without looking and what is used, each one apart and with
// the answers behind it. There is no global score.
import { useCallback, useState } from "react";
import { api } from "../../ipc/api";
import type { DomainProgress } from "../../ipc/bindings/learn/DomainProgress";
import type { Recommendations } from "../../ipc/bindings/learn/Recommendations";
import { tools } from "../../ipc/learnTools";
import { durationText } from "../../shared/dates";
import { useLoad } from "../../shared/useLoad";
import { Bar } from "./Bar";
import { Problem } from "../../shared/bits";
import { GoalsBlock } from "./goals/GoalsBlock";
import { countOf, domainLook } from "./labels";
import type { LearnLayer } from "./LearnLayers";
import { JotButton } from "./notes/JotButton";
import { Suggestions } from "./progress/Suggestions";
import { useRefresh } from "./useRefresh";

const goals = () => tools.getGoals();
const suggestions = () => tools.getSuggestions(false);

export function LearnProgressScreen({ refresh, onOpen }: { refresh: number; onOpen: (l: LearnLayer) => void }) {
  const progress = useLoad(api.getLearnProgress);
  const own = useLoad(goals);
  const next = useLoad(suggestions);
  const [left, setLeft] = useState<Recommendations>();
  const { reload: readNext } = next;
  useRefresh(refresh, progress.reload);
  useRefresh(refresh, own.reload);
  useRefresh(
    refresh,
    useCallback(() => {
      setLeft(undefined);
      readNext();
    }, [readNext]),
  );
  const p = progress.data;
  if (!p && !progress.error) return <p className="loading">Cargando…</p>;
  return (
    <main className="page page-pad">
      <header className="page-head">
        <div>
          <h1>Avance</h1>
          {p && <p className="lead">Los últimos {p.days} días.</p>}
        </div>
        <JotButton />
      </header>
      {progress.error && (
        <p className="banner banner-error" role="alert">
          {progress.error}
        </p>
      )}
      {p?.domains.map((d) => (
        <Domain key={d.domainId} d={d} onCompare={() => onOpen({ kind: "compare", domainId: d.domainId })} />
      ))}
      <p className="muted">Ver un documental o añadir tarjetas no cuenta como aprendido.</p>
      <Problem text={own.error ?? next.error} />
      {own.data && <GoalsBlock goals={own.data} onOpen={(id) => onOpen({ kind: "goal", id })} onAdd={() => onOpen({ kind: "new-goal" })} onPast={() => onOpen({ kind: "past-goals" })} />}
      {next.data && <Suggestions data={left ?? next.data} onChanged={setLeft} onOpen={onOpen} />}
      <section aria-labelledby="learn-keep">
        <h2 id="learn-keep">Para guardar</h2>
        <ul className="rows">
          <li>
            <button type="button" onClick={() => onOpen({ kind: "reports" })}>
              <b>Informes</b>
              <span>De un mes o de un año</span>
            </button>
          </li>
          <li>
            <button type="button" onClick={() => onOpen({ kind: "milestones" })}>
              <b>Hitos</b>
              <span>Tus primeras veces y los momentos que añadas</span>
            </button>
          </li>
        </ul>
      </section>
    </main>
  );
}

function Domain({ d, onCompare }: { d: DomainProgress; onCompare: () => void }) {
  return (
    <section className="avance" data-domain={domainLook(d.domainId)} aria-label={d.name}>
      <div>
        <h2>{d.name}</h2>
        <p>{d.studyMinutes > 0 ? `${durationText(d.studyMinutes)} de estudio` : "Sin estudio estos días"}</p>
        <button type="button" className="btn-text" aria-label={`Comparar ${d.name} con antes`} onClick={onCompare}>
          Comparar con antes
        </button>
      </div>
      {d.enough ? (
        <div>
          <b>
            {d.recalled} de {d.asked}
          </b>
          <p>sin mirar</p>
          <Bar value={d.recalled} of={d.asked} />
        </div>
      ) : (
        <div>
          <b>Aún son pocas</b>
          <p>{d.asked === 0 ? "Sin respuestas todavía no se puede saber cómo vas." : `Con ${countOf(d.asked, "respuesta", "respuestas")} todavía no se puede saber cómo vas.`}</p>
        </div>
      )}
      <div>
        <b>{countOf(d.used, "vez", "veces")}</b>
        <p>usado en una frase, un ejemplo o en la vida real</p>
      </div>
      <div>
        <b>
          {d.cardsKnown} de {d.cards}
        </b>
        <p>tarjetas recordadas alguna vez, desde el principio</p>
        <Bar value={d.cardsKnown} of={d.cards} />
      </div>
    </section>
  );
}
