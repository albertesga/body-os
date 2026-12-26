// In Practicar: the videos that ask for something today, and nothing when none does.
import type { DueFollowUp } from "../../../ipc/bindings/learn/DueFollowUp";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { countOf } from "../labels";
import { clock } from "../toolLabels";
import { useRefresh } from "../useRefresh";
import { ToVerify } from "./VideoClose";

const pending = () => tools.getVideosPending();

export function PendingVideos(props: { refresh: number; onRecall: (f: DueFollowUp) => void; onWatch: (sourceId: number) => void }) {
  const load = useLoad(pending);
  useRefresh(props.refresh, load.reload);
  const p = load.data;
  if (!p) return <Problem text={load.error} />;
  if (!p.open && p.followUps.length === 0 && p.toVerify.length === 0) return null;
  return (
    <section className="aside" aria-label="Vídeos">
      <ul className="rows">
        {p.followUps.map((f) => (
          <li key={f.id} className="row-line">
            <span>
              <b>¿Qué recuerdas de «{f.sourceTitle}»?</b>
            </span>
            <button type="button" className="btn btn-primary" aria-label={`Recordar «${f.sourceTitle}»`} onClick={() => props.onRecall(f)}>
              Recordarlo
            </button>
          </li>
        ))}
        {p.open && (
          <li className="row-line">
            <span>
              <b>Tienes a medias «{p.open.sourceTitle}»</b> Vas por {clock(p.open.positionSeconds)}
            </span>
            <button type="button" className="btn" onClick={() => props.onWatch(p.open!.sourceId)}>
              Seguir el vídeo
            </button>
          </li>
        )}
      </ul>
      {p.toVerify.length > 0 && (
        <Fold summary={countOf(p.toVerify.length, "cosa por comprobar", "cosas por comprobar")}>
          <ToVerify notes={p.toVerify.map((x) => x.note)} onChanged={load.reload} about={(n) => p.toVerify.find((x) => x.note.id === n.id)!.sourceTitle} />
        </Fold>
      )}
    </section>
  );
}
