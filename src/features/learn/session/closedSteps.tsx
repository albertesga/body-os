// Steps with a closed answer: choose, order or match.
import { useEffect, useState } from "react";
import type { Step } from "../../../ipc/bindings/learn/Step";
import { cardLang } from "../labels";
import { move, stepTitle } from "./copy";
import { Big, Frame, OptionButton, useStepKeys } from "./Frame";
import { speak } from "./speech";
import type { Answer } from "./useRecorder";

export interface StepProps {
  step: Step;
  domainId: string;
  answered: boolean;
  onAnswer: (a: Answer) => void;
}

const Sound = () => (
  <svg viewBox="0 0 24 24" width="1.2em" height="1.2em" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11" />
  </svg>
);

/** Reads a text aloud, and again more slowly. */
export function Listen({ text, big }: { text: string; big?: boolean }) {
  return (
    <div className={big ? "ses-listen" : "row"}>
      <button type="button" className={big ? "play" : "btn"} aria-label={big ? "Volver a escuchar" : undefined} onClick={() => speak(text)}>
        <Sound />
        {!big && "Escuchar"}
      </button>
      <button type="button" className={big ? "btn btn-outline" : "btn"} onClick={() => speak(text, "slow")}>
        Más despacio
      </button>
    </div>
  );
}

/** What the question is about. */
export function Question({ text, detail, lang }: { text: string; detail?: string; lang?: string }) {
  return (
    <>
      {text && <Big lang={lang}>{text}</Big>}
      {detail && <p className="stage-note">{detail}</p>}
    </>
  );
}

/** One right option: meaning, term, century, technique, true or false, listening and clues. */
export function ChoiceStep({ step, domainId, answered, onAnswer }: StepProps) {
  const [chosen, setChosen] = useState<string>();
  const [hints, setHints] = useState(1);
  const clues = step.format === "who";
  const lang = cardLang(domainId);
  useEffect(() => {
    if (step.format === "listen" && step.speak) speak(step.speak);
  }, [step]);
  const check = (id: string | undefined) => {
    if (answered || !id) return;
    setChosen(id);
    const ok = step.correct.includes(id);
    onAnswer({ ok, rating: ok ? 3 : 1, text: step.options.find((o) => o.id === id)?.text });
  };
  useStepKeys({
    onNumber: (n) => !answered && step.options[n - 1] && setChosen(step.options[n - 1]!.id),
    onEnter: answered ? undefined : () => check(chosen),
  });
  const shown = answered ? step.hints : step.hints.slice(0, hints);
  return (
    <Frame
      title={stepTitle(step, domainId)}
      stage={
        step.format === "listen" && step.speak ? (
          <Listen text={step.speak} big />
        ) : clues ? (
          <ul className="ses-clues">
            {shown.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        ) : (
          <Question text={step.question} detail={step.detail} lang={step.target === "meaning" ? lang : undefined} />
        )
      }
      footer={
        clues && hints < step.hints.length ? (
          <button type="button" className="btn-text" onClick={() => setHints(hints + 1)}>
            Otra pista
          </button>
        ) : (
          <p className="muted small">También con los números y la tecla Intro.</p>
        )
      }
    >
      <div className="opts">
        {step.options.map((o, i) => (
          <OptionButton
            key={o.id}
            number={i + 1}
            lang={step.target === "term" ? lang : undefined}
            disabled={answered}
            onClick={() => check(o.id)}
            state={answered ? (step.correct.includes(o.id) ? "right" : o.id === chosen ? "wrong" : "idle") : o.id === chosen ? "selected" : "idle"}
          >
            {o.text}
          </OptionButton>
        ))}
      </div>
    </Frame>
  );
}

/** Two facts, half a screen each. */
export function BeforeStep({ step, domainId, answered, onAnswer }: StepProps) {
  const [chosen, setChosen] = useState<string>();
  const check = (id: string | undefined) => {
    if (answered || !id) return;
    setChosen(id);
    const ok = step.correct.includes(id);
    onAnswer({ ok, rating: ok ? 3 : 1, text: step.options.find((o) => o.id === id)?.text, headline: ok ? undefined : "Era al revés" });
  };
  useStepKeys({
    onNumber: (n) => !answered && step.options[n - 1] && setChosen(step.options[n - 1]!.id),
    onEnter: answered ? undefined : () => check(chosen),
  });
  useEffect(() => {
    if (answered) return;
    const onKey = (e: KeyboardEvent) => {
      const at = e.key === "ArrowLeft" ? 0 : e.key === "ArrowRight" ? 1 : -1;
      if (at < 0 || !step.options[at]) return;
      e.preventDefault();
      setChosen(step.options[at].id);
      document.querySelectorAll<HTMLElement>(".ses [data-option]")[at]?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [answered, step]);
  return (
    <Frame title={stepTitle(step, domainId)} footer={<p className="muted small">También con las flechas y la tecla Intro.</p>}>
      <div className="halves">
        {step.options.map((o) => {
          const right = step.correct.includes(o.id);
          return (
            <button key={o.id} type="button" data-option data-r={answered ? (right ? "right" : "wrong") : o.id === chosen ? "selected" : undefined} aria-pressed={!answered && o.id === chosen} disabled={answered} onClick={() => check(o.id)}>
              {answered && right && <span>✓ Fue antes</span>}
              <Big>{o.text}</Big>
            </button>
          );
        })}
      </div>
    </Frame>
  );
}

/** Two columns. A wrong pair can be tried again, but its cards count as missed. */
export function MatchStep({ step, domainId, answered, onAnswer }: StepProps) {
  type Side = "left" | "right";
  const [picked, setPicked] = useState<{ side: Side; id: number }>();
  const [solved, setSolved] = useState<number[]>([]);
  const [missed, setMissed] = useState<number[]>([]);
  const [clash, setClash] = useState<{ left: number; right: number }>();
  useEffect(() => {
    if (!clash) return;
    const t = setTimeout(() => setClash(undefined), 700);
    return () => clearTimeout(t);
  }, [clash]);
  const pick = (side: Side, id: number) => {
    setClash(undefined);
    if (!picked || picked.side === side) return setPicked({ side, id });
    const left = side === "left" ? id : picked.id;
    const right = side === "right" ? id : picked.id;
    setPicked(undefined);
    if (left !== right) {
      setMissed((m) => [...new Set([...m, left, right])]);
      return setClash({ left, right });
    }
    const done = [...solved, id];
    setSolved(done);
    if (done.length < step.pairs.length) return;
    onAnswer({
      ok: missed.length === 0,
      rating: missed.length === 0 ? 3 : 1,
      missed,
      headline: missed.length === 0 ? "Todas a la primera" : `${step.pairs.length - missed.length} de ${step.pairs.length} a la primera`,
    });
  };
  const state = (side: Side, id: number) => (solved.includes(id) ? "right" : clash?.[side] === id ? "wrong" : picked?.side === side && picked.id === id ? "selected" : undefined);
  const column = (side: Side, label: string, rows: { id: number; text: string }[]) => (
    <div role="group" aria-label={label}>
      {rows.map((r) => {
        const s = state(side, r.id);
        return (
          <button key={r.id} type="button" data-option data-r={s} aria-pressed={s === "selected"} disabled={answered || s === "right"} lang={side === "left" ? cardLang(domainId) : undefined} onClick={() => pick(side, r.id)}>
            {r.text}
          </button>
        );
      })}
    </div>
  );
  return (
    <Frame title={stepTitle(step, domainId)} footer={<p className="muted small">Elige uno de cada columna.</p>}>
      <div className="ses-pairs">
        {column("left", "Términos", step.pairs.map((p) => ({ id: p.itemId, text: p.left })))}
        {column("right", "Significados", step.options.map((o) => ({ id: Number(o.id), text: o.text })))}
      </div>
      <p role="status" className="sr-only">
        {clash ? "Esa pareja no es correcta" : solved.length > 0 ? `${solved.length} de ${step.pairs.length} parejas` : ""}
      </p>
    </Frame>
  );
}

export function OrderWordsStep({ step, domainId, answered, onAnswer }: StepProps) {
  const [used, setUsed] = useState<string[]>([]);
  const text = (id: string) => step.options.find((o) => o.id === id)?.text ?? "";
  const sentence = used.map(text).join(" ");
  const check = () => {
    if (answered || used.length === 0) return;
    // Repeated words are interchangeable: what counts is the sentence.
    const ok = sentence === step.answer;
    onAnswer({ ok, rating: ok ? 3 : 1, text: sentence });
  };
  useStepKeys({ onEnter: answered ? undefined : check });
  return (
    <Frame
      title={stepTitle(step, domainId)}
      stage={<Question text={step.question} />}
      footer={
        <>
          <button type="button" className="btn-go" onClick={check} disabled={used.length === 0}>
            Comprobar
          </button>
          <button type="button" className="btn-text" onClick={() => setUsed([])} disabled={used.length === 0}>
            Empezar de nuevo
          </button>
        </>
      }
    >
      <div role="group" aria-label="Tu frase" className="ses-words ses-sentence" lang="en">
        {used.map((id) => (
          <button key={id} type="button" disabled={answered} onClick={() => setUsed(used.filter((u) => u !== id))}>
            {text(id)}
          </button>
        ))}
      </div>
      {!answered && (
        <div role="group" aria-label="Palabras" className="ses-words" lang="en">
          {step.options.map((o) => (
            <button key={o.id} type="button" disabled={used.includes(o.id)} onClick={() => setUsed([...used, o.id])}>
              {o.text}
            </button>
          ))}
        </div>
      )}
    </Frame>
  );
}

export function TimelineStep({ step, domainId, answered, onAnswer }: StepProps) {
  const [order, setOrder] = useState(() => step.options.map((o) => o.id));
  const shown = answered ? step.correct : order;
  const text = (id: string) => step.options.find((o) => o.id === id)?.text ?? "";
  const check = () => {
    if (answered) return;
    const ok = order.every((id, i) => id === step.correct[i]);
    // As a review it only scores the card that is asked: what goes before it and what goes after.
    const asked = String(step.itemIds[0]);
    const earlier = (ids: string[]) => ids.slice(0, ids.indexOf(asked)).sort().join();
    const placed = step.record.kind === "review" ? earlier(order) === earlier(step.correct) : ok;
    onAnswer({ ok, rating: placed ? 3 : 1, attempt: { order: order.map(Number) }, headline: ok ? "Orden correcto" : "Este es el orden correcto" });
  };
  useStepKeys({ onEnter: answered ? undefined : check });
  return (
    <Frame
      title={stepTitle(step, domainId)}
      footer={
        <button type="button" className="btn-go" onClick={check}>
          Comprobar
        </button>
      }
    >
      <ol className="ses-line">
        {shown.map((id, i) => (
          <li key={id}>
            <span>{text(id)}</span>
            {!answered && (
              <>
                <button type="button" aria-label={`Subir ${text(id)}`} disabled={i === 0} onClick={() => setOrder(move(order, i, -1))}>
                  ↑
                </button>
                <button type="button" aria-label={`Bajar ${text(id)}`} disabled={i === order.length - 1} onClick={() => setOrder(move(order, i, 1))}>
                  ↓
                </button>
              </>
            )}
          </li>
        ))}
      </ol>
    </Frame>
  );
}
