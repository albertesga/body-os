// Steps said aloud. Nothing is recorded: the user listens to themselves and judges.
import { useState } from "react";
import { Listen, Question, type StepProps } from "./closedSteps";
import { stepTitle } from "./copy";
import { Frame, useStepKeys } from "./Frame";
import { Criteria } from "./openSteps";
import { SelfGrade } from "./SelfGrade";
import { selfAnswer } from "./selfAnswer";
import { stopSpeaking, useCanSpeak } from "./speech";
import { Timer } from "./Timer";

/** A whole sentence said aloud from its translation, then compared. */
export function SayStep({ step, domainId, onAnswer }: StepProps) {
  const [shown, setShown] = useState(false);
  const canSpeak = useCanSpeak();
  const grade = (n: number) => {
    const a = selfAnswer(n);
    if (a) onAnswer(a);
  };
  useStepKeys({ onNumber: shown ? grade : undefined, onEnter: shown ? undefined : () => setShown(true) });
  return (
    <Frame
      title={stepTitle(step, domainId)}
      stage={<Question text={step.question} detail={step.detail} />}
      footer={
        shown ? (
          <SelfGrade onGrade={grade} />
        ) : (
          <button type="button" className="btn-go" onClick={() => setShown(true)}>
            Ya la he dicho, ver la respuesta
          </button>
        )
      }
    >
      {shown ? (
        <>
          <p role="status" lang="en" className="fb">
            <b>{step.answer}</b>
          </p>
          {canSpeak && step.speak && <Listen text={step.speak} />}
        </>
      ) : (
        <p>Di la frase entera en voz alta antes de mirar.</p>
      )}
    </Frame>
  );
}

type Stage = "prepare" | "speak" | "compare" | "judge";

/** Speaking task: prepare, speak against the clock, compare with a model answer and only then
 * judge it. */
export function SpeakStep({ step, domainId, onAnswer }: StepProps) {
  const canSpeak = useCanSpeak();
  const [stage, setStage] = useState<Stage>("prepare");
  const [attempt, setAttempt] = useState(1);
  const [timeUp, setTimeUp] = useState(false);
  const [met, setMet] = useState<string[]>([]);
  const { task } = step;
  const seconds = (attempt === 1 ? step.seconds : task?.repeatSeconds) ?? 60;
  const toggle = (key: string) => setMet((m) => (m.includes(key) ? m.filter((k) => k !== key) : [...m, key]));
  const start = () => {
    stopSpeaking(); // The model is not heard while speaking.
    setTimeUp(false);
    setStage("speak");
  };
  const repeat = () => {
    setAttempt((n) => n + 1);
    start();
  };
  const save = () =>
    onAnswer({
      ok: met.length > 0,
      rating: met.length === step.criteria.length ? 3 : met.length > 0 ? 2 : 1,
      text: "",
      attempt: { text: "", rubric: Object.fromEntries(step.criteria.map((c) => [c.key, met.includes(c.key)])) },
    });
  const compare = () => setStage("compare");
  const judge = () => {
    stopSpeaking();
    setStage("judge");
  };
  useStepKeys({
    onNumber: stage === "judge" ? (n) => step.criteria[n - 1] && toggle(step.criteria[n - 1]!.key) : undefined,
    onEnter: { prepare: start, speak: compare, compare: judge, judge: save }[stage],
  });
  const title = { prepare: `${stepTitle(step, domainId)}: prepárate`, speak: "Habla en voz alta", compare: "Compara con un modelo", judge: "¿Qué has conseguido?" }[stage];
  const go = { prepare: { label: "Empezar a hablar", run: start }, speak: { label: "He terminado", run: compare }, compare: { label: "Seguir", run: judge }, judge: { label: "Guardar", run: save } }[stage];
  return (
    <Frame
      title={title}
      stage={<Question text={step.question} detail={step.detail} lang="en" />}
      footer={
        <>
          <button type="button" className="btn-go" onClick={go.run}>
            {go.label}
          </button>
          {stage === "prepare" && <p className="muted small">Piensa ideas sueltas, no frases enteras.</p>}
          {stage === "speak" && <p className="muted small">Si te falta una palabra, explícala con otras.</p>}
          {stage === "compare" && (
            <button type="button" className="btn-text" onClick={repeat}>
              Repetir en {task?.repeatSeconds ?? seconds} segundos
            </button>
          )}
          {stage === "judge" && (
            <button type="button" className="btn-text" onClick={compare}>
              Volver al modelo
            </button>
          )}
        </>
      }
    >
      {stage === "judge" && <Criteria step={step} met={met} onToggle={toggle} />}
      {stage === "compare" && (
        <>
          <div className="fb">
            <b>Una respuesta posible</b>
            <p lang="en">{step.answer}</p>
          </div>
          {canSpeak && step.speak && <Listen text={step.speak} />}
          {task && (
            <p>
              <b>Para seguir hablando: </b>
              <span lang="en">{task.followUp}</span>
            </p>
          )}
        </>
      )}
      {(stage === "prepare" || stage === "speak") && (
        <>
          <Timer key={`${stage}-${attempt}`} auto seconds={stage === "prepare" ? (task?.prepareSeconds ?? 30) : seconds} onEnd={() => setTimeUp(true)} />
          {timeUp && <p role="status">{stage === "prepare" ? "Tiempo de preparar. Empieza a hablar cuando quieras." : "Tiempo. Acaba la frase y termina."}</p>}
          {task && (
            <div className="ses-task">
              <div>
                <h2>Cubre estos puntos</h2>
                <ul>
                  {task.points.map((x) => (
                    <li key={x}>{x}</li>
                  ))}
                </ul>
              </div>
              <div>
                <h2>Intenta usar</h2>
                <ul className="pills" lang="en">
                  {task.useful.map((x) => (
                    <li key={x}>{x}</li>
                  ))}
                </ul>
              </div>
            </div>
          )}
        </>
      )}
    </Frame>
  );
}
