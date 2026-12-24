import { useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ExerciseMark } from "../../ipc/bindings/ExerciseMark";

export type Removed = { mark: ExerciseMark; text: string };

/** Notice of a mark just removed, with the way back. It takes the focus the removed row had. */
export function RemovedMark(props: { removed: Removed; onRestored: () => void }) {
  const { mark, text } = props.removed;
  const [error, setError] = useState<string>();
  const notice = useRef<HTMLParagraphElement>(null);
  useEffect(() => notice.current?.focus(), []);
  const restore = async () => {
    try {
      const { exercise_id, performed_at, performed_on, load_kg, reps, duration_s, rir } = mark;
      await api.saveExerciseMark(null, { exercise_id, performed_at, performed_on, load: load_kg, unit: "kg", reps, duration_s, rir });
      props.onRestored();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <>
      <p className="banner undo" role="status" tabIndex={-1} ref={notice}>
        Has quitado {text}.{" "}
        <button type="button" className="btn-text" onClick={() => void restore()}>
          Deshacer
        </button>
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
