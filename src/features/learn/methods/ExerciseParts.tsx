// What an exercise shows besides the answer of the user: its cards and what they say.
import type { DateFlag } from "../../../ipc/bindings/learn/DateFlag";
import type { Exercise } from "../../../ipc/bindings/learn/Exercise";
import type { ExerciseFeedback } from "../../../ipc/bindings/learn/ExerciseFeedback";
import type { ExerciseItem } from "../../../ipc/bindings/learn/ExerciseItem";

export const DATE_FLAG: Record<DateFlag, string> = { approximate: "Fecha aproximada", uncertain: "Fecha incierta", disputed: "Fecha en disputa" };

/** The cards the exercise is about, on the colour of the domain. An interpretation says that it
 * is one, and which others compete with it. */
export function StageCards({ cards, prompt }: { cards: ExerciseItem[]; prompt: string }) {
  const [only] = cards;
  // The card is already the big text: only what it adds.
  if (cards.length === 1 && only!.title === prompt) return <Notes card={only!} />;
  if (cards.length === 0) return null;
  return (
    <ul className="ses-clues" aria-label="Tarjetas del ejercicio">
      {cards.map((c) => (
        <li key={c.id}>
          {c.title || c.typeLabel}
          <Notes card={c} />
        </li>
      ))}
    </ul>
  );
}

function Notes({ card: c }: { card: ExerciseItem }) {
  const notes = [
    c.summary,
    c.isInterpretation && "Es una interpretación de alguien, no un hecho.",
    c.dateFlag && `${DATE_FLAG[c.dateFlag]}.`,
    c.competingInterpretations.length > 0 && `Otras interpretaciones: ${c.competingInterpretations.join("; ")}.`,
  ].filter((n) => !!n);
  return notes.map((n) => (
    <p key={String(n)} className="stage-note">
      {n}
    </p>
  ));
}

/** What the card says, once the user has tried. The right option and the right order are shown
 * on the answer itself. */
export function Compare({ feedback: f, exercise: x }: { feedback: ExerciseFeedback; exercise: Exercise }) {
  const nameOf = (id: number) => (x.items.length > 1 ? x.items.find((i) => i.id === id)?.title : undefined);
  if (!f.answer && f.model.length === 0 && f.examples.length === 0) return null;
  return (
    <section aria-label="Lo que dice la tarjeta">
      {f.answer && <p className="ses-answer pre">{f.answer}</p>}
      {f.model.length > 0 && (
        <dl className="card-details">
          {f.model.map((m, i) => (
            <div key={i}>
              <dt>{[nameOf(m.itemId), m.label].filter(Boolean).join(": ")}</dt>
              <dd>{m.value}</dd>
            </div>
          ))}
        </dl>
      )}
      {f.examples.map((e) => (
        <p key={e} className="fb">
          {e}
        </p>
      ))}
    </section>
  );
}
