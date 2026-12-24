// Runs the steps of a session, of one exercise or of the reviews of the day. Each answer is
// saved as it is given; what is missed comes back once before the end.
import { useEffect, useMemo, useRef, useState, type ComponentType, type RefObject } from "react";
import { api, errorMessage } from "../../../ipc/api";
import type { LessonSummary } from "../../../ipc/bindings/learn/LessonSummary";
import type { Step } from "../../../ipc/bindings/learn/Step";
import { cardLang, domainLook } from "../labels";
import { BeforeStep, ChoiceStep, MatchStep, OrderWordsStep, TimelineStep, type StepProps } from "./closedSteps";
import { PHASE } from "./copy";
import { VerdictContext } from "./Frame";
import { MeetStep, RecallStep, UseStep, WriteStep } from "./openSteps";
import { RoundEnd, StudyEnd } from "./SessionEnd";
import { stopSpeaking, useCanSpeak, useStopSpeaking } from "./speech";
import { SayStep, SpeakStep } from "./spokenSteps";
import { withRepeat } from "./steps";
import { useRecorder, type Answer } from "./useRecorder";

/** The user already compared with the answer: no verdict afterwards. */
const SELF_JUDGED: Step["format"][] = ["recall", "say", "speak", "minute", "punchlines", "sentence"];
/** Reviews answered without seeing the answer: choosing it or ordering facts is not recalling. */
const RECALLED: Step["format"][] = ["recall", "gap"];

const VIEWS: Partial<Record<Step["format"], ComponentType<StepProps>>> = {
  before: BeforeStep,
  match: MatchStep,
  order_words: OrderWordsStep,
  timeline: TimelineStep,
  translate: WriteStep,
  gap: WriteStep,
  fix: WriteStep,
  dictation: WriteStep,
  recall: RecallStep,
  say: SayStep,
  speak: SpeakStep,
  minute: UseStep,
  punchlines: UseStep,
  sentence: UseStep,
};

export interface Run {
  kind: "session" | "round" | "review";
  title: string;
  domainId: string;
  steps: Step[];
  /** Domain of each step, when they are not all of the same one. */
  domains?: Record<string, string>;
  /** Guided session the answers belong to. */
  sessionId?: number;
  /** Session of the week it was started from. */
  blockId?: number | null;
  note?: string | null;
}

/** `closeRef` receives what closing the layer means now: to ask first, or to leave. */
export function SessionPlayer(props: { run: Run; againBusy: boolean; againError?: string; closeRef: RefObject<() => void>; onAgain: () => void; onExit: () => void }) {
  const { run } = props;
  useStopSpeaking();
  const canSpeak = useCanSpeak();
  const recorder = useRecorder({ domainId: run.domainId, sessionId: run.sessionId });
  const [steps, setSteps] = useState(run.steps);
  const [at, setAt] = useState(0);
  const [verdict, setVerdict] = useState<Answer>();
  const [score, setScore] = useState({ right: 0, total: 0 });
  const [leaving, setLeaving] = useState(false);
  const [summary, setSummary] = useState<LessonSummary>();
  const [endError, setEndError] = useState<string>();
  const shownAt = useRef(new Date());
  const step = steps[at];
  const done = !step;
  const repeated = step?.id.endsWith("-again") ?? false;
  const domainId = (step && run.domains?.[step.id.replace(/-again$/, "")]) ?? run.domainId;

  const close = async (completed: boolean) => {
    await recorder.settle();
    if (run.sessionId === undefined) return;
    setEndError(undefined);
    try {
      setSummary(await api.finishStudy({ session_id: run.sessionId, block_id: run.blockId ?? null, completed }));
    } catch (e) {
      setEndError(errorMessage(e));
    }
  };
  const go = (next: number, list = steps) => {
    stopSpeaking();
    setVerdict(undefined);
    shownAt.current = new Date();
    setAt(next);
    if (next >= list.length) void close(true);
  };
  /** Whether the first answer to a step says something at the end. */
  const counts = (s: Step) => !repeated && s.phase !== "use" && (run.kind !== "review" || RECALLED.includes(s.format));
  const missedAgain = (s: Step) => {
    const list = withRepeat(steps, at);
    // On a board the missed pair is tried again right there, and a round of timelines can be
    // repeated whole.
    const again = !repeated && s.phase !== "use" && (s.format === "timeline" ? run.kind !== "round" : s.format !== "match");
    if (again) setSteps(list);
    return again ? list : steps;
  };
  const answer = (a: Answer) => {
    if (!step || verdict) return;
    recorder.save(step, a, shownAt.current);
    // "A medias" does not come back, and it is not said to be recalled either.
    if (counts(step)) setScore((s) => ({ right: s.right + (a.ok && a.rating === 3 ? 1 : 0), total: s.total + 1 }));
    const list = a.ok ? steps : missedAgain(step);
    if (SELF_JUDGED.includes(step.format)) go(at + 1, list);
    else setVerdict(a);
  };
  /** The answer was valid although the check did not recognise it. */
  const accept = () => {
    if (!step) return;
    recorder.correct(step.id, 3);
    setSteps((s) => s.filter((x) => x.id !== `${step.id}-again`));
    if (counts(step)) setScore((s) => ({ ...s, right: s.right + 1 }));
    setVerdict({ ok: true, rating: 3, headline: "Anotada como válida" });
  };
  /** The check took it for good, but the user had written or meant something else. */
  const reject = () => {
    if (!step) return;
    recorder.correct(step.id, 1);
    missedAgain(step);
    if (counts(step)) setScore((s) => ({ ...s, right: s.right - 1 }));
    setVerdict({ ok: false, rating: 1, headline: "Anotada como fallo" });
  };
  const leave = async () => {
    // What was answered is already saved; the session is closed with its time.
    if (!done) await close(false);
    else await recorder.settle();
    props.onExit();
  };
  const again = async () => {
    await recorder.settle();
    props.onAgain();
  };
  const willRepeat = step ? steps.some((s, i) => i > at && s.id === `${step.id}-again`) : false;

  const { closeRef } = props;
  useEffect(() => {
    closeRef.current = () => (done ? void leave() : setLeaving((l) => !l));
  });

  const View = step && (VIEWS[step.format] ?? ChoiceStep);
  const end = { againBusy: props.againBusy, againError: props.againError, onAgain: () => void again(), onLeave: () => void leave() };
  return (
    <div className="ses" data-domain={domainLook(domainId)}>
      {!done && <Steps steps={steps} at={at} />}
      <div className="ses-notes">
        {leaving && !done && (
          <div role="alertdialog" aria-label="Salir de la sesión" className="fb">
            <p>¿Salir ahora? Lo que has respondido ya está guardado.</p>
            <div className="row">
              <button type="button" autoFocus className="btn btn-primary" onClick={() => setLeaving(false)}>
                Seguir aquí
              </button>
              <button type="button" className="btn" onClick={() => void leave()}>
                Salir
              </button>
            </div>
          </div>
        )}
        {run.note && at === 0 && !done && <p className="fb">{run.note}</p>}
        {recorder.error && (
          <div role="alert" className="banner banner-error">
            <p>No se ha guardado una respuesta: {recorder.error}</p>
            <button type="button" className="btn" onClick={recorder.retry}>
              Reintentar
            </button>
          </div>
        )}
      </div>
      {step && View && (
        <VerdictContext.Provider
          value={
            verdict && (
              <Verdict
                step={step}
                answer={verdict}
                lang={step.target === "meaning" || step.format === "listen" ? undefined : cardLang(domainId)}
                willRepeat={willRepeat}
                onNext={() => go(at + 1)}
                onAccept={!repeated && !verdict.ok && step.accepted.length > 0 && verdict.text ? accept : undefined}
                onReject={!repeated && verdict.ok && View === WriteStep ? reject : undefined}
                onHard={
                  verdict.ok && verdict.rating === 3 && step.phase === "recall" && step.record.kind === "review"
                    ? () => {
                        recorder.correct(step.id, 2);
                        setVerdict({ ...verdict, rating: 2, headline: "Correcto. Volverá un poco antes" });
                      }
                    : undefined
                }
              />
            )
          }
        >
          {step.format === "card" ? (
            <MeetStep key={step.id} step={step} domainId={domainId} canSpeak={canSpeak} onNext={() => go(at + 1)} />
          ) : (
            <View key={step.id} step={step} domainId={domainId} answered={verdict !== undefined} onAnswer={answer} />
          )}
        </VerdictContext.Provider>
      )}
      {done && (run.kind === "session" ? <StudyEnd {...end} summary={summary} error={endError} onRetry={() => void close(true)} /> : <RoundEnd {...end} review={run.kind === "review"} title={run.title} score={score} />)}
    </div>
  );
}

/** Where the session is: its parts, each one filling up. A single part only counts the steps. */
function Steps({ steps, at }: { steps: Step[]; at: number }) {
  const parts = useMemo(() => {
    const phases = [...new Set(steps.map((s) => s.phase))];
    return phases.map((phase) => ({ phase, of: steps.map((s, i) => (s.phase === phase ? i : -1)).filter((i) => i >= 0) }));
  }, [steps]);
  const now = steps[at]?.phase;
  return (
    <div className="ses-steps">
      <ol aria-label="Partes de la sesión">
        {parts.map(({ phase, of }) => (
          <li key={phase} aria-current={parts.length > 1 && phase === now ? "step" : undefined}>
            <i>
              <b style={{ width: `${(of.filter((i) => i < at).length / of.length) * 100}%` }} />
            </i>
            {parts.length > 1 && PHASE[phase]}
          </li>
        ))}
      </ol>
      <p role="progressbar" aria-label="Avance de la sesión" aria-valuemin={0} aria-valuemax={steps.length} aria-valuenow={at}>
        {at + 1} de {steps.length}
      </p>
    </div>
  );
}

function Verdict(props: { step: Step; answer: Answer; lang?: string; willRepeat: boolean; onNext: () => void; onAccept?: () => void; onReject?: () => void; onHard?: () => void }) {
  const { step, answer: a } = props;
  const next = useRef<HTMLButtonElement>(null);
  useEffect(() => next.current?.focus(), []);
  return (
    <div className="ses-actions">
      <div role="status" className="fb" data-r={a.ok ? "right" : "wrong"}>
        <b>
          {a.ok ? "✓ " : ""}
          {a.headline ?? (a.ok ? "Correcto" : "No era eso")}
        </b>
        {step.format !== "match" && step.answer && <p lang={props.lang}>{step.answer}</p>}
        {step.explanation && step.explanation !== step.answer && <p>{step.explanation}</p>}
        {props.willRepeat && <p className="muted">Volverá a salir antes de terminar.</p>}
      </div>
      <button ref={next} type="button" className="btn-go" onClick={props.onNext}>
        Seguir
      </button>
      {props.onAccept && (
        <button type="button" className="btn-text" onClick={props.onAccept}>
          Mi respuesta era válida
        </button>
      )}
      {props.onReject && (
        <button type="button" className="btn-text" onClick={props.onReject}>
          No era eso
        </button>
      )}
      {props.onHard && (
        <button type="button" className="btn-text" onClick={props.onHard}>
          Me ha costado
        </button>
      )}
    </div>
  );
}
