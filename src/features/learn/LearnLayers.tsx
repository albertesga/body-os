// What Aprender opens over any screen: a topic, a card, a documentary or a session. Only the
// last one is on screen; closing it shows the one before, read again.
import type { LearnState } from "../../ipc/bindings/LearnState";
import { CardLayer } from "./CardLayer";
import { FilmLayer } from "./FilmLayer";
import { SessionLayer, type StudyTarget } from "./session/SessionLayer";
import { TopicLayer } from "./TopicLayer";
import { useLearnState } from "./useLearnState";

export type LearnLayer = { kind: "topic"; domainId: string; moduleKey: string } | { kind: "card"; id: number } | { kind: "film"; key: string } | { kind: "study"; target: StudyTarget };

export function LearnLayers(props: { layer: LearnLayer; onOpen: (l: LearnLayer) => void; onClose: () => void; onStudied: () => void }) {
  const { layer: l } = props;
  if (l.kind === "study") return <SessionLayer target={l.target} onExit={props.onStudied} />;
  return <Sheets {...props} layer={l} />;
}

function Sheets(props: { layer: Exclude<LearnLayer, { kind: "study" }>; onOpen: (l: LearnLayer) => void; onClose: () => void }) {
  const learn = useLearnState();
  if (!learn.data) return null;
  return <Sheet {...props} state={learn.data} />;
}

function Sheet({ layer: l, state, onOpen, onClose }: { layer: Exclude<LearnLayer, { kind: "study" }>; state: LearnState; onOpen: (l: LearnLayer) => void; onClose: () => void }) {
  const study = (target: StudyTarget) => onOpen({ kind: "study", target });
  if (l.kind === "card") return <CardLayer key={l.id} id={l.id} state={state} onClose={onClose} />;
  if (l.kind === "film") return <FilmLayer key={l.key} filmKey={l.key} minutes={state.session_minutes} onStudy={study} onClose={onClose} />;
  return (
    <TopicLayer
      key={l.moduleKey}
      domainId={l.domainId}
      moduleKey={l.moduleKey}
      minutes={state.session_minutes}
      onStudy={study}
      onOpenCard={(id) => onOpen({ kind: "card", id })}
      onOpenFilm={(key) => onOpen({ kind: "film", key })}
      onClose={onClose}
    />
  );
}
