import { SELF } from "./selfAnswer";

/** How a self-judged answer went. */
export function SelfGrade({ onGrade }: { onGrade: (n: number) => void }) {
  return (
    <div className="ses-grade" role="group" aria-label="¿Cómo ha ido?">
      <p>¿Cómo ha ido?</p>
      <div>
        {SELF.map((s, i) => (
          <button key={s.rating} type="button" data-option onClick={() => onGrade(i + 1)}>
            <kbd aria-hidden="true">{i + 1}</kbd>
            {s.label}
          </button>
        ))}
      </div>
    </div>
  );
}
