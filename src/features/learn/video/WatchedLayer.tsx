import type { LearnState } from "../../../ipc/bindings/LearnState";
import { Layer } from "../../../shared/Layer";
import { VideoClose } from "./VideoClose";

/** What was left of a video already watched, opened later from its source. */
export function WatchedLayer(props: { sessionId: number; state: LearnState; onClose: () => void; onOpenCard: (id: number) => void }) {
  return (
    <Layer label="Vídeo visto" onClose={props.onClose}>
      <VideoClose sessionId={props.sessionId} state={props.state} onDone={props.onClose} onOpenCard={props.onOpenCard} />
    </Layer>
  );
}
