// The goals under way, in Avance: how far each one is, with what it counts one press away.
import type { Goals } from "../../../ipc/bindings/learn/Goals";
import { Bar } from "../Bar";
import { domainLook } from "../labels";
import { dateText, isOpen, isReached } from "./goals";

export function GoalsBlock({ goals, onOpen, onAdd, onPast }: { goals: Goals; onOpen: (id: number) => void; onAdd: () => void; onPast: () => void }) {
  const open = goals.goals.filter(isOpen);
  const over = goals.goals.length - open.length;
  return (
    <section aria-labelledby="learn-goals">
      <h2 id="learn-goals">Tus metas</h2>
      {open.length === 0 && <p className="muted">Una meta cuenta algo que haces, como recordar 50 tarjetas o contar 3 historias, y se mueve sola cuando lo haces.</p>}
      <ul className="learn-goals">
        {open.map((g) => (
          <li key={g.id} data-domain={domainLook(g.domainId)}>
            <button type="button" onClick={() => onOpen(g.id)}>
              <b>{g.title}</b>
              <span>
                {g.progress.current} de {g.progress.target} {g.unit}
              </span>
              <Bar value={g.progress.current} of={g.progress.target} />
              <small>{g.status === "paused" ? "En pausa" : isReached(g) ? "Has llegado" : dateText(g)}</small>
            </button>
          </li>
        ))}
      </ul>
      <div className="row">
        <button type="button" className="btn" onClick={onAdd}>
          Añadir una meta
        </button>
        {over > 0 && (
          <button type="button" className="btn-text" onClick={onPast}>
            Ver las terminadas ({over})
          </button>
        )}
      </div>
    </section>
  );
}
