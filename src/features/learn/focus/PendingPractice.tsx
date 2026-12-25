// In Practicar: the session left halfway and the skills that are due today, if any.
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import type { LearnLayer } from "../LearnLayers";
import { DueSkills } from "../methods/DueSkills";
import { useRefresh } from "../useRefresh";
import { minutesOf } from "./parts";

const open = () => tools.getOpenFocus();
const plans = () => tools.getPracticePlans();

export function PendingPractice(props: { refresh: number; onOpen: (l: LearnLayer) => void }) {
  const session = useLoad(open);
  const due = useLoad(plans);
  useRefresh(props.refresh, session.reload);
  useRefresh(props.refresh, due.reload);
  const s = session.data;
  const some = !!due.data && due.data.queue.today.length > 0;
  return (
    <>
      <Problem text={session.error ?? due.error} />
      {(s || some) && (
        <section className="aside" aria-label="Pendiente">
          {s && (
            <ul className="rows">
              <li className="row-line">
                <span>
                  <b>Tienes una sesión a medias</b> {s.itemTitle ?? s.topicName ?? s.domainName}, {minutesOf(s.activeSeconds)} de {s.plannedMinutes} min
                </span>
                <div className="row">
                  <button type="button" className="btn btn-primary" onClick={() => props.onOpen({ kind: "focus" })}>
                    Seguirla
                  </button>
                  <button type="button" className="btn-text" onClick={() => props.onOpen({ kind: "focus", ending: true })}>
                    Terminarla
                  </button>
                </div>
              </li>
            </ul>
          )}
          {some && <DueSkills data={due.data!} onPractise={(target) => props.onOpen({ kind: "method", target })} />}
        </section>
      )}
    </>
  );
}
