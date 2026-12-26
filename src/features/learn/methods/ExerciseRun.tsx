// One exercise of any method: the user tries, compares it with what the card says and judges
// it. What is shown depends only on how the method is answered.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import type { AttemptAnswer } from "../../../ipc/bindings/learn/AttemptAnswer";
import type { AttemptResult } from "../../../ipc/bindings/learn/AttemptResult";
import type { Exercise } from "../../../ipc/bindings/learn/Exercise";
import type { ExerciseFeedback } from "../../../ipc/bindings/learn/ExerciseFeedback";
import type { MethodAssessment } from "../../../ipc/bindings/learn/MethodAssessment";
import type { MethodView } from "../../../ipc/bindings/learn/MethodView";
import type { RetrievalOutcome } from "../../../ipc/bindings/learn/RetrievalOutcome";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { countOf, lowerFirst } from "../labels";
import { Big, Frame, useStepKeys } from "../session/Frame";
import { SelfGrade } from "../session/SelfGrade";
import { SELF } from "../session/selfAnswer";
import { AnswerFields, answered } from "./AnswerFields";
import { Compare, StageCards } from "./ExerciseParts";
import { RepeatOf } from "./RepeatOf";

/** Part of a session of the user where the exercise is done. */
export type FocusPlace = { sessionId: number; position: number };

export interface RunProps {
  domainId: string;
  method: MethodView;
  assessment: MethodAssessment;
  focus?: FocusPlace;
  /** Attempt that this one repeats. */
  repeats?: number | null;
  /** Whether there is something written that is not saved yet. */
  onDirty?: (dirty: boolean) => void;
  onSaved?: (r: AttemptResult) => void;
  onOpenCard?: (id: number) => void;
  /** Shown beside the exercise, such as the choice of another method. */
  aside?: ReactNode;
}

export function ExerciseRun(props: RunProps) {
  const [round, setRound] = useState(0);
  return <Round key={round} {...props} onNext={() => setRound(round + 1)} />;
}

type RoundProps = RunProps & { onNext: () => void };

function Round(props: RoundProps) {
  const { domainId, method, focus } = props;
  const sessionId = focus?.sessionId ?? null;
  const load = useLoad(useCallback(() => tools.generateExercise({ domainId, methodKey: method.key, itemIds: [], seed: null, focusSessionId: sessionId }), [domainId, method.key, sessionId]));
  if (load.data?.status === "ready") return <Attempt {...props} exercise={load.data} />;
  if (!load.data && !load.error) return <p className="loading">Preparando el ejercicio…</p>;
  return (
    <Frame title={method.label} footer={null}>
      {props.aside}
      <Problem text={load.error} />
      {load.data && (
        <p className="fb" role="status">
          <b>Faltan tarjetas para este ejercicio</b>
          {load.data.reason}. {usesText(method)}
        </p>
      )}
    </Frame>
  );
}

/** The kinds of card a method works with. */
export const usesText = (m: MethodView) =>
  m.contentTypeLabels.some((t) => t.key === "*") ? "Sirve con cualquier tarjeta." : `Usa tarjetas de: ${m.contentTypeLabels.map((t) => lowerFirst(t.label)).join(", ")}.`;

const OUTCOME: Record<RetrievalOutcome, string> = { success: "Correcto", partial: "Casi", fail: "No era eso" };

/** The result in words: what the app checked, what the user said, or how many criteria are met. */
function resultText(r: AttemptResult, kind: MethodAssessment["kind"], criteria: number): string {
  const { answer, outcome } = r.attempt;
  if (kind === "auto_check") return outcome ? OUTCOME[outcome] : "Guardado";
  if (criteria > 0) return `Guardado: cumple ${Object.values(answer.rubric).filter(Boolean).length} de ${criteria}`;
  const said = SELF.find((s) => s.outcome === answer.selfOutcome);
  return said ? `Guardado: ${said.label.toLowerCase()}` : "Guardado";
}

function Attempt({ exercise: x, ...props }: RoundProps & { exercise: Exercise }) {
  const { domainId, method, assessment, focus, onDirty } = props;
  const [answer, setAnswer] = useState<AttemptAnswer>(() => ({
    text: "",
    selfOutcome: null,
    choice: null,
    order: x.items.map((i) => i.id),
    fields: {},
    responses: Array.from({ length: x.minResponses ?? 0 }, () => ""),
    rubric: {},
    notes: "",
  }));
  const [feedback, setFeedback] = useState<ExerciseFeedback>();
  const [result, setResult] = useState<AttemptResult>();
  const [repeats, setRepeats] = useState<number | null>(props.repeats ?? null);
  const [startedAt] = useState(() => Date.now());
  const { busy, error, act } = useAct();
  const set = (patch: Partial<AttemptAnswer>) => setAnswer((a) => ({ ...a, ...patch }));

  const dirty = !result && answered(x, answer);
  useEffect(() => {
    onDirty?.(dirty);
    return () => onDirty?.(false);
  }, [dirty, onDirty]);

  // What the app can check by itself is not judged by the user.
  const judged = assessment.kind !== "auto_check";
  const place = { domainId, methodKey: method.key, itemIds: x.itemIds, seed: x.seed };
  const reveal = () => void act(() => tools.revealExercise(place), setFeedback);
  const save = (final: AttemptAnswer) =>
    void act(
      () =>
        tools.submitExercise({
          ...place,
          answer: { ...final, responses: final.responses.filter((r) => r.trim()) },
          durationSeconds: Math.round((Date.now() - startedAt) / 1000),
          repeatsAttemptId: repeats,
          focusSessionId: focus?.sessionId ?? null,
          stagePosition: focus?.position ?? null,
        }),
      (r) => {
        setAnswer(r.attempt.answer);
        setFeedback(r.feedback);
        setResult(r);
        props.onSaved?.(r);
      },
    );
  const grade = (n: number) => {
    const s = SELF[n - 1];
    if (s) save({ ...answer, selfOutcome: s.outcome });
  };
  const selfRated = assessment.kind === "self_rating";
  // Comparing comes after trying: a text needs something written.
  const writes = x.interaction === "structured" || x.interaction === "log" || x.interaction === "multi_response";
  const ready = x.interaction === "choice" ? answer.choice !== null : !writes || answered(x, answer);
  const check = () => {
    if (busy || !ready) return;
    if (judged) reveal();
    else save(answer);
  };
  const comparing = !!feedback && !result;
  useStepKeys({ onNumber: comparing && selfRated && !busy ? grade : undefined, onEnter: feedback ? undefined : check });

  const cards = x.items.filter((i) => i.title || i.summary);
  const lonely = x.interaction === "ordering" || (!x.prompt && cards.length === 0);
  const instructions = x.instructions || method.instructions;
  const footer = result ? (
    <Result result={result} text={resultText(result, assessment.kind, assessment.criteria.length)} onNext={props.onNext} onOpenCard={props.onOpenCard} />
  ) : comparing ? (
    selfRated ? (
      <SelfGrade onGrade={grade} />
    ) : (
      <button type="button" className="btn-go" disabled={busy} onClick={() => save({ ...answer, rubric: Object.fromEntries(assessment.criteria.map((c) => [c.key, answer.rubric[c.key] ?? false])) })}>
        Guardar
      </button>
    )
  ) : (
    <button type="button" className="btn-go" disabled={busy || !ready} onClick={check}>
      {!judged ? "Comprobar" : selfRated ? "Ver la respuesta" : "Comparar"}
    </button>
  );
  return (
    <Frame
      title={method.label}
      stage={
        lonely ? undefined : (
          <>
            {x.prompt && <Big>{x.prompt}</Big>}
            <StageCards cards={cards} prompt={x.prompt} />
          </>
        )
      }
      footer={
        <>
          <Problem text={error} />
          {footer}
          {props.aside}
        </>
      }
    >
      {!feedback && (lonely || instructions !== x.prompt) && <p className="muted">{instructions}</p>}
      {x.repeatable && !feedback && <RepeatOf domainId={domainId} method={method} value={repeats} onChange={setRepeats} />}
      <AnswerFields exercise={x} answer={answer} locked={!!feedback} feedback={feedback} onChange={set} />
      {feedback && <Compare feedback={feedback} exercise={x} />}
      {comparing && assessment.criteria.length > 0 && (
        <fieldset className="q">
          <legend>Mira si lo tuyo…</legend>
          {assessment.criteria.map((c) => (
            <label key={c.key} className="wk-check">
              <input type="checkbox" checked={answer.rubric[c.key] ?? false} onChange={(e) => set({ rubric: { ...answer.rubric, [c.key]: e.target.checked } })} />
              {c.label}
            </label>
          ))}
        </fieldset>
      )}
    </Frame>
  );
}

function Result({ result: r, text, onNext, onOpenCard }: { result: AttemptResult; text: string; onNext: () => void; onOpenCard?: (id: number) => void }) {
  const { previous: p, daysSincePrevious: days, createdItemId } = r;
  const before = p && [p.answer.notes, p.answer.text, ...p.answer.responses].filter(Boolean).join("\n");
  return (
    <>
      <div className="fb" role="status" data-r={r.attempt.outcome === "success" ? "right" : undefined}>
        <b>{text}</b>
        {createdItemId !== null && <p>También la tienes como tarjeta.</p>}
      </div>
      {p && (
        <div className="fb">
          <b>La vez anterior{days ? `, hace ${countOf(days, "día", "días")}` : ""}</b>
          {before && <p className="pre">{before}</p>}
        </div>
      )}
      <button type="button" className="btn-go" autoFocus onClick={onNext}>
        Otro
      </button>
      {createdItemId !== null && onOpenCard && (
        <button type="button" className="btn-text" onClick={() => onOpenCard(createdItemId)}>
          Ver la tarjeta
        </button>
      )}
    </>
  );
}
