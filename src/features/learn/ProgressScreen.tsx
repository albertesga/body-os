// Avance: time, what is remembered without looking and what is used, each one apart and with
// the answers behind it. There is no global score.
import { api } from "../../ipc/api";
import type { DomainProgress } from "../../ipc/bindings/learn/DomainProgress";
import { durationText } from "../../shared/dates";
import { useLoad } from "../../shared/useLoad";
import { countOf, domainLook } from "./labels";

const Bar = ({ value, of }: { value: number; of: number }) => (
  <span className="bar-track" aria-hidden="true">
    <i style={{ width: `${of > 0 ? Math.min(100, (value / of) * 100) : 0}%` }} />
  </span>
);

export function LearnProgressScreen() {
  const progress = useLoad(api.getLearnProgress);
  const p = progress.data;
  if (!p && !progress.error) return <p className="loading">Cargando…</p>;
  return (
    <main className="page page-pad">
      <header className="page-head">
        <div>
          <h1>Avance</h1>
          {p && <p className="lead">Los últimos {p.days} días.</p>}
        </div>
      </header>
      {progress.error && (
        <p className="banner banner-error" role="alert">
          {progress.error}
        </p>
      )}
      {p?.domains.map((d) => (
        <Domain key={d.domainId} d={d} />
      ))}
      <p className="muted">Ver un documental o añadir tarjetas no cuenta como aprendido.</p>
    </main>
  );
}

function Domain({ d }: { d: DomainProgress }) {
  return (
    <section className="avance" data-domain={domainLook(d.domainId)} aria-label={d.name}>
      <div>
        <h2>{d.name}</h2>
        <p>{d.studyMinutes > 0 ? `${durationText(d.studyMinutes)} de estudio` : "Sin estudio estos días"}</p>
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
