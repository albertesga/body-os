// A session the user sets up: how it is prepared, how it runs and what is left of it. It goes
// on where it was left.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { FocusRun } from "./FocusRun";
import { FocusSetupForm, type FocusStart } from "./FocusSetupForm";
import { FocusSummary } from "./FocusSummary";
import { WorkshopLayer } from "../workshop/WorkshopLayer";

const open = () => tools.getOpenFocus();

export function FocusLayer(props: { state: LearnState; start?: FocusStart; ending?: boolean; onClose: () => void; onOpenCard: (id: number) => void }) {
  const load = useLoad(open);
  const [session, setSession] = useState<FocusSessionDetail>();
  const s = session ?? load.data;
  if (s?.workshop && s.status !== "completed") return <WorkshopLayer target={{ domainId: s.domainId, moduleKey: s.workshop }} ending={props.ending} onExit={props.onClose} />;
  if (s && s.status !== "completed") return <FocusRun key={s.id} session={s} ending={props.ending} state={props.state} onFinished={setSession} onOpenCard={props.onOpenCard} onClose={props.onClose} />;
  return (
    <Layer label="Sesión a medida" onClose={props.onClose}>
      {s ? (
        <FocusSummary session={s} onOpenCard={props.onOpenCard} onDone={props.onClose} />
      ) : load.data === null ? (
        <FocusSetupForm state={props.state} start={props.start} onStarted={setSession} />
      ) : load.error ? (
        <div className="layer-form">
          <Problem text={load.error} />
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}
