// What Aprender opens over any screen: a topic, a card, a source, a video or a session. Only the
// last one is on screen; closing it shows the one before, read again.
import type { LearnState } from "../../ipc/bindings/LearnState";
import { CardLayer } from "./CardLayer";
import { FilmLayer } from "./FilmLayer";
import { FocusLayer } from "./focus/FocusLayer";
import type { FocusStart } from "./focus/FocusSetupForm";
import { PastSessionLayer, SessionsLayer } from "./focus/SessionsLayer";
import { GoalLayer } from "./goals/GoalLayer";
import { NewGoalLayer } from "./goals/NewGoalLayer";
import { PastGoalsLayer } from "./goals/PastGoalsLayer";
import { MethodLayer, type MethodTarget } from "./methods/MethodLayer";
import { MethodsLayer } from "./methods/MethodsLayer";
import { PlansLayer, type PlanSeed } from "./methods/PlansLayer";
import { WorksLayer } from "./methods/WorksLayer";
import { OrganizeLayer } from "./organize/OrganizeLayer";
import { CompareLayer } from "./progress/CompareLayer";
import { MilestonesLayer } from "./progress/MilestonesLayer";
import { ReportLayer, ReportsLayer } from "./progress/ReportsLayer";
import { SessionLayer, type StudyTarget } from "./session/SessionLayer";
import { SourceLayer } from "./sources/SourceLayer";
import { TopicLayer } from "./TopicLayer";
import { useLearnState } from "./useLearnState";
import { FollowUpLayer } from "./video/FollowUpLayer";
import { VideoLayer } from "./video/VideoLayer";
import { WatchedLayer } from "./video/WatchedLayer";
import { WorkshopLayer } from "./workshop/WorkshopLayer";

export type LearnLayer =
  | { kind: "topic"; domainId: string; moduleKey: string }
  | { kind: "card"; id: number }
  | { kind: "film"; key: string }
  | { kind: "source"; id: number }
  /** A video of a source, from a second if one is given. */
  | { kind: "video"; sourceId: number; at?: number }
  /** What was left of a video already watched. */
  | { kind: "watched"; sessionId: number }
  | { kind: "follow-up"; id: number }
  /** A session the user sets up, or the one left halfway. */
  | { kind: "focus"; start?: FocusStart; ending?: boolean }
  | { kind: "sessions" }
  | { kind: "past-session"; id: number }
  | { kind: "methods"; domainId?: string }
  | { kind: "method"; target: MethodTarget }
  | { kind: "plans"; seed?: PlanSeed }
  | { kind: "works" }
  | { kind: "organize" }
  /** A domain next to its period before. */
  | { kind: "compare"; domainId: string }
  | { kind: "goal"; id: number }
  | { kind: "new-goal" }
  | { kind: "past-goals" }
  | { kind: "reports" }
  | { kind: "report"; id: number }
  | { kind: "milestones" }
  | { kind: "study"; target: StudyTarget };

type Sheet = Exclude<LearnLayer, { kind: "study" }>;

export function LearnLayers(props: { layer: LearnLayer; onOpen: (l: LearnLayer) => void; onClose: () => void; onStudied: () => void }) {
  const { layer: l } = props;
  if (l.kind === "study") {
    const { target } = l;
    return target.kind === "workshop" ? <WorkshopLayer target={target} onExit={props.onStudied} /> : <SessionLayer target={target} onExit={props.onStudied} />;
  }
  return <Sheets {...props} layer={l} />;
}

function Sheets(props: { layer: Sheet; onOpen: (l: LearnLayer) => void; onClose: () => void }) {
  const learn = useLearnState();
  if (!learn.data) return null;
  return <OneSheet {...props} state={learn.data} />;
}

function OneSheet({ layer: l, state, onOpen, onClose }: { layer: Sheet; state: LearnState; onOpen: (l: LearnLayer) => void; onClose: () => void }) {
  const study = (target: StudyTarget) => onOpen({ kind: "study", target });
  const openCard = (id: number) => onOpen({ kind: "card", id });
  switch (l.kind) {
    case "card":
      return <CardLayer key={l.id} id={l.id} state={state} onClose={onClose} onOpenCard={openCard} onStudy={(start) => onOpen({ kind: "focus", start })} />;
    case "film":
      return <FilmLayer key={l.key} filmKey={l.key} state={state} onStudy={study} onClose={onClose} />;
    case "source":
      return (
        <SourceLayer
          key={l.id}
          id={l.id}
          state={state}
          onClose={onClose}
          onOpenCard={openCard}
          onWatch={(sourceId, at) => onOpen({ kind: "video", sourceId, at })}
          onOpenWatched={(sessionId) => onOpen({ kind: "watched", sessionId })}
        />
      );
    case "video":
      return <VideoLayer key={l.sourceId} sourceId={l.sourceId} at={l.at} state={state} onClose={onClose} onOpenCard={openCard} />;
    case "watched":
      return <WatchedLayer key={l.sessionId} sessionId={l.sessionId} state={state} onClose={onClose} onOpenCard={openCard} />;
    case "follow-up":
      return <FollowUpLayer key={l.id} id={l.id} onClose={onClose} onOpenCard={openCard} />;
    case "focus":
      return <FocusLayer state={state} start={l.start} ending={l.ending} onClose={onClose} onOpenCard={openCard} />;
    case "sessions":
      return <SessionsLayer onClose={onClose} onOpen={(id) => onOpen({ kind: "past-session", id })} />;
    case "past-session":
      return <PastSessionLayer key={l.id} id={l.id} onClose={onClose} onOpenCard={openCard} />;
    case "methods":
      return <MethodsLayer state={state} domainId={l.domainId} onClose={onClose} onOpenMethod={(domainId, methodKey) => onOpen({ kind: "method", target: { domainId, methodKey } })} />;
    case "method":
      return <MethodLayer key={l.target.methodKey} target={l.target} onClose={onClose} onOpenCard={openCard} onPlan={(domainId, methodKey) => onOpen({ kind: "plans", seed: { domainId, methodKey } })} />;
    case "plans":
      return <PlansLayer state={state} seed={l.seed} onClose={onClose} onPractise={(target) => onOpen({ kind: "method", target })} />;
    case "works":
      return <WorksLayer state={state} onClose={onClose} onOpenCard={openCard} />;
    case "organize":
      return <OrganizeLayer state={state} onClose={onClose} />;
    case "compare":
      return <CompareLayer state={state} domainId={l.domainId} onClose={onClose} />;
    case "goal":
      return <GoalLayer key={l.id} id={l.id} state={state} onClose={onClose} />;
    case "new-goal":
      return <NewGoalLayer state={state} onClose={onClose} />;
    case "past-goals":
      return <PastGoalsLayer onClose={onClose} onOpen={(id) => onOpen({ kind: "goal", id })} />;
    case "reports":
      return <ReportsLayer onClose={onClose} onOpen={(id) => onOpen({ kind: "report", id })} />;
    case "report":
      return <ReportLayer key={l.id} id={l.id} state={state} onClose={onClose} onOpenCard={openCard} />;
    case "milestones":
      return <MilestonesLayer state={state} onClose={onClose} />;
    case "topic":
      return (
        <TopicLayer
          key={l.moduleKey}
          domainId={l.domainId}
          moduleKey={l.moduleKey}
          minutes={state.session_minutes}
          onStudy={study}
          onOpenCard={openCard}
          onOpenFilm={(key) => onOpen({ kind: "film", key })}
          onClose={onClose}
        />
      );
  }
}
