// The moments worth keeping, newest first: the ones the data tells and the user's own.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { TimelineEvent } from "../../../ipc/bindings/learn/TimelineEvent";
import { tools } from "../../../ipc/learnTools";
import { todayIso } from "../../../shared/dates";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";
import { domainLook, longDate } from "../labels";

const timeline = () => tools.getTimeline();

export function MilestonesLayer({ state, onClose }: { state: LearnState; onClose: () => void }) {
  const load = useLoad(timeline);
  const [saved, setSaved] = useState<TimelineEvent[]>();
  const [editing, setEditing] = useState<TimelineEvent | "new" | null>(null);
  const events = [...(saved ?? load.data ?? [])].sort((a, b) => b.date.localeCompare(a.date));
  return (
    <Layer label="Hitos" onClose={onClose}>
      <div className="wide-sheet narrow">
        <h1>Hitos</h1>
        <Problem text={load.error} />
        {editing ? (
          <MilestoneForm
            state={state}
            event={editing === "new" ? null : editing}
            onSaved={(all) => {
              setSaved(all);
              setEditing(null);
            }}
            onCancel={() => setEditing(null)}
          />
        ) : (
          <button type="button" className="btn btn-primary" onClick={() => setEditing("new")}>
            Añadir un hito
          </button>
        )}
        {load.data && events.length === 0 && <p className="muted">Aquí irán apareciendo tus primeras veces. También puedes añadir las tuyas, como tu primera charla en inglés.</p>}
        <ol className="moments">
          {events.map((e, i) => (
            <li key={`${e.date}-${i}`} data-domain={domainLook(e.domainId)}>
              <time dateTime={e.date}>{longDate(e.date)}</time>
              <b>{e.title}</b>
              {e.note && <p>{e.note}</p>}
              {e.milestoneId !== null && (
                <button type="button" className="btn-text" aria-label={`Cambiar «${e.title}»`} onClick={() => setEditing(e)}>
                  Cambiar
                </button>
              )}
            </li>
          ))}
        </ol>
      </div>
    </Layer>
  );
}

function MilestoneForm(props: { state: LearnState; event: TimelineEvent | null; onSaved: (all: TimelineEvent[]) => void; onCancel: () => void }) {
  const { event } = props;
  const [title, setTitle] = useState(event?.title ?? "");
  const [day, setDay] = useState(event?.date ?? todayIso());
  const [domainId, setDomainId] = useState(event?.domainId ?? null);
  const [note, setNote] = useState(event?.note ?? "");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      aria-label={event ? "Cambiar el hito" : "Hito nuevo"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.addMilestone({ occurredOn: day, title, domainId, note, supersedes: event?.milestoneId ?? null }), props.onSaved);
      }}
    >
      <label>
        Qué pasó
        <input autoFocus value={title} placeholder="Primera charla en inglés" onChange={(e) => setTitle(e.target.value)} />
      </label>
      <div className="pair">
        <label>
          Cuándo
          <input type="date" value={day} onChange={(e) => setDay(e.target.value)} />
        </label>
        <label>
          De qué
          <select value={domainId ?? ""} onChange={(e) => setDomainId(e.target.value || null)}>
            <option value="">De nada en particular</option>
            {chosenDomains(props.state).map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <label>
        Notas (si quieres)
        <textarea rows={2} value={note} onChange={(e) => setNote(e.target.value)} />
      </label>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || !title.trim() || !day}>
          Guardar el hito
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
