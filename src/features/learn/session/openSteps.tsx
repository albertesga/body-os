// Steps where the user meets a card, writes or remembers on their own.
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../../ipc/api";
import type { Step } from "../../../ipc/bindings/learn/Step";
import { cardLang } from "../labels";
import { Listen, Question, type StepProps } from "./closedSteps";
import { productionLabel, stepTitle } from "./copy";
import { Frame, OptionButton, useStepKeys } from "./Frame";
import { SelfGrade } from "./SelfGrade";
import { selfAnswer } from "./selfAnswer";
import { speak } from "./speech";
import { Timer } from "./Timer";

/** A new card, before any question about it. */
export function MeetStep({ step, domainId, onNext, canSpeak }: { step: Step; domainId: string; onNext: () => void; canSpeak: boolean }) {
  useStepKeys({ onEnter: onNext });
  const [example, translation] = step.hints;
  const lang = cardLang(domainId);
  const said = step.speak && example && example !== step.speak ? `${step.speak}. ${example}` : step.speak;
  return (
    <Frame
      title={stepTitle(step, domainId)}
      stage={<Question text={step.question} lang={lang} />}
      footer={
        <button type="button" className="btn-go" onClick={onNext}>
          Seguir
        </button>
      }
    >
      {step.detail && <p className="muted">{step.detail}</p>}
      <p className="ses-answer">{step.answer}</p>
      {step.explanation && step.explanation !== step.answer && <p className="lead">{step.explanation}</p>}
      {example && (
        <p className="fb">
          <b lang={lang}>{example}</b>
          {translation}
        </p>
      )}
      {canSpeak && said && <Listen text={said} />}
    </Frame>
  );
}

const PLACEHOLDER = { en: "Escribe en inglés", es: "Escribe en español", any: "Escribe tu respuesta" };

/** Written answer checked in Rust: translation, correction, gap and dictation. */
export function WriteStep({ step, domainId, answered, onAnswer }: StepProps) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const dictation = step.format === "dictation";
  const language = domainId !== "english" ? "any" : dictation || step.format !== "translate" || step.target === "term" ? "en" : "es";
  useEffect(() => {
    if (dictation && step.speak) speak(step.speak);
  }, [dictation, step]);
  const check = async () => {
    if (answered || busy || !text.trim()) return;
    setBusy(true);
    setError(undefined);
    try {
      const v = await api.checkAnswer(step.itemIds[0] ?? 0, step.accepted, text);
      onAnswer({ ok: v !== "wrong", rating: v === "wrong" ? 1 : 3, text, ...(v === "typo" ? { typo: true, headline: "Correcto, con una errata" } : {}) });
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  useStepKeys({ onEnter: answered ? undefined : () => void check() });
  return (
    <Frame
      title={stepTitle(step, domainId)}
      stage={dictation && step.speak ? <Listen text={step.speak} big /> : <Question text={step.question} detail={step.detail} lang={step.target === "meaning" || step.format === "gap" || step.format === "fix" ? cardLang(domainId) : undefined} />}
      footer={
        <>
          <button type="button" className="btn-go" onClick={() => void check()} disabled={busy || !text.trim()}>
            Comprobar
          </button>
          <button type="button" className="btn-text" onClick={() => onAnswer({ ok: false, rating: 1, headline: "Esta era la respuesta" })}>
            No lo sé
          </button>
        </>
      }
    >
      {dictation && <p className="muted">{step.hints.join(" ")}</p>}
      <input
        className="ans"
        autoFocus
        aria-label="Tu respuesta"
        lang={language === "en" ? "en" : "es"}
        autoComplete="off"
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        maxLength={500}
        disabled={answered}
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder={PLACEHOLDER[language]}
      />
      {error && (
        <p role="alert" className="banner banner-error">
          {error}
        </p>
      )}
    </Frame>
  );
}

/** Free recall: the answer stays hidden until the attempt, then the user compares and judges. */
export function RecallStep({ step, domainId, onAnswer }: StepProps) {
  const [text, setText] = useState("");
  const [shown, setShown] = useState(false);
  const grade = (n: number) => {
    const a = selfAnswer(n);
    if (a) onAnswer({ ...a, text });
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
            Ver la respuesta
          </button>
        )
      }
    >
      <textarea
        className="ans"
        aria-label="Tu respuesta (opcional)"
        rows={3}
        maxLength={4000}
        disabled={shown}
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="Dilo en voz alta o escríbelo antes de mirar"
      />
      {shown && (
        <div role="status" className="fb">
          <b>{step.answer || "Esta tarjeta no tiene respuesta guardada: compara con lo que sabes."}</b>
          {step.explanation && step.explanation !== step.answer && step.explanation}
        </div>
      )}
    </Frame>
  );
}

/** What an own production meets. */
export function Criteria(props: { step: Step; met: string[]; onToggle: (key: string) => void }) {
  return (
    <div role="group" aria-label="Criterios" className="opts">
      {props.step.criteria.map((c, i) => (
        <OptionButton key={c.key} number={i + 1} state={props.met.includes(c.key) ? "selected" : "idle"} onClick={() => props.onToggle(c.key)}>
          {c.label}
        </OptionButton>
      ))}
    </div>
  );
}

/** Own production: two sentences, three punchlines or a one-minute argument, judged with its
 * criteria. */
export function UseStep({ step, domainId, onAnswer }: StepProps) {
  const minute = step.format === "minute";
  const [texts, setTexts] = useState(() => Array.from({ length: Math.max(1, step.minResponses) }, () => ""));
  const [timeUp, setTimeUp] = useState(false);
  const [judging, setJudging] = useState(false);
  const [met, setMet] = useState<string[]>([]);
  const filled = texts.map((t) => t.trim()).filter(Boolean);
  const ready = minute || filled.length > 0;
  const toggle = (key: string) => setMet((m) => (m.includes(key) ? m.filter((k) => k !== key) : [...m, key]));
  const finish = () => {
    const rubric = Object.fromEntries(step.criteria.map((c) => [c.key, met.includes(c.key)]));
    const text = filled.join("\n");
    const attempt =
      step.record.kind === "practice" && step.record.methodKey === "en_productive_vocab"
        ? { fields: Object.fromEntries(filled.map((t, i) => [`sentence_${i + 1}`, t])), rubric }
        : minute
          ? { text, rubric }
          : { responses: filled, rubric };
    onAnswer({ ok: met.length > 0, rating: met.length === step.criteria.length ? 3 : met.length > 0 ? 2 : 1, text: minute ? text : "", attempt });
  };
  const label = (i: number) => (minute ? "Tu idea principal (opcional)" : texts.length > 1 ? `${productionLabel(step, domainId)} ${i + 1}` : productionLabel(step, domainId));
  const next = () => (step.criteria.length === 0 ? finish() : setJudging(true));
  useStepKeys({ onNumber: judging ? (n) => step.criteria[n - 1] && toggle(step.criteria[n - 1]!.key) : undefined, onEnter: judging ? finish : undefined });
  return (
    <Frame
      title={judging ? "¿Qué cumple?" : stepTitle(step, domainId)}
      stage={<Question text={step.question} detail={step.detail} lang={step.format === "sentence" ? cardLang(domainId) : undefined} />}
      footer={
        judging ? (
          <>
            <button type="button" className="btn-go" onClick={finish}>
              Guardar
            </button>
            <button type="button" className="btn-text" onClick={() => setJudging(false)}>
              Volver a mi texto
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn-go" onClick={next} disabled={!ready}>
              He terminado
            </button>
            <p className="muted small">{minute ? "Afirmación, una razón, un ejemplo y cierre." : "No tiene que ser perfecto: tiene que ser tuyo."}</p>
          </>
        )
      }
    >
      {judging ? (
        <>
          {filled.length > 0 && (
            <div className="fb">
              {filled.map((t, i) => (
                <p key={i}>{t}</p>
              ))}
            </div>
          )}
          {step.answer && (
            <p>
              Ejemplo de la tarjeta: <span lang={cardLang(domainId)}>{step.answer}</span>
            </p>
          )}
          <Criteria step={step} met={met} onToggle={toggle} />
        </>
      ) : (
        <>
          {minute && step.seconds !== null && <Timer seconds={step.seconds} onEnd={() => setTimeUp(true)} />}
          {timeUp && <p role="status">Tiempo. Apunta tu idea principal o termina.</p>}
          {texts.map((t, i) => (
            <textarea
              key={i}
              className="ans"
              autoFocus={i === 0 && !minute}
              aria-label={label(i)}
              rows={texts.length > 1 ? 2 : 3}
              maxLength={2000}
              value={t}
              onChange={(e) => setTexts(texts.map((x, k) => (k === i ? e.target.value : x)))}
              placeholder={label(i)}
            />
          ))}
        </>
      )}
    </Frame>
  );
}
