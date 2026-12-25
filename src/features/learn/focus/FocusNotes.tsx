import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../../../ipc/api";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Problem } from "../../../shared/bits";

/** Notes of the session: they save themselves, also when going to another part. */
export function FocusNotes({ session: s }: { session: FocusSessionDetail }) {
  const [text, setText] = useState<string>();
  const [error, setError] = useState<string>();
  const last = useRef<string | undefined>(undefined);
  const id = s.id;
  // They may have been written in an earlier part, after the session was read.
  useEffect(() => {
    let live = true;
    tools.getFocus(id).then(
      (d) => {
        if (!live) return;
        last.current = d.notes;
        setText(d.notes);
      },
      (e) => live && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [id]);
  const save = useCallback(
    (notes: string) => {
      if (last.current === undefined || notes === last.current) return;
      last.current = notes;
      tools.saveFocusNotes({ sessionId: id, notes }).then(
        () => setError(undefined),
        (e) => {
          last.current = "";
          setError(errorMessage(e));
        },
      );
    },
    [id],
  );
  const latest = useRef("");
  useEffect(() => {
    if (text === undefined) return;
    latest.current = text;
    const t = setTimeout(() => save(text), 1500);
    return () => clearTimeout(t);
  }, [text, save]);
  useEffect(() => () => save(latest.current), [save]);
  return (
    <Fold summary="Notas de la sesión">
      <div className="mini-form">
        <Problem text={error} />
        <textarea aria-label="Notas de la sesión" rows={4} disabled={text === undefined} value={text ?? ""} onChange={(e) => setText(e.target.value)} onBlur={() => save(latest.current)} />
        <p className="muted">Se guardan solas.</p>
      </div>
    </Fold>
  );
}
