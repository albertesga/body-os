// What every module says and asks about its files: where something was saved and the word that
// has to be written before replacing or deleting the data.
import { useState, type ReactNode } from "react";
import { Problem, useAct } from "./bits";

/** "24 de diciembre de 2026, 13:20", in the time of the user. */
export const moment = (iso: string) => new Date(iso).toLocaleString("es-ES", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });

export const Saved = ({ name }: { name: string | null }) =>
  name ? (
    <p className="banner banner-ok" role="status">
      Guardado como «{name}».
    </p>
  ) : null;

/** Nothing happens until the word is written; Rust checks it again. */
export function Confirm(props: {
  label: string;
  text?: string;
  word: string;
  action: string;
  /** What the button says meanwhile, if it can take a while. */
  doing?: string;
  onConfirm: (word: string) => Promise<unknown>;
  onDone: () => void;
  onCancel: () => void;
  children?: ReactNode;
}) {
  const [word, setWord] = useState("");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      aria-label={props.label}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => props.onConfirm(word), props.onDone);
      }}
    >
      {props.text && <p>{props.text}</p>}
      {props.children}
      <label>
        Escribe {props.word} para confirmarlo
        <input autoFocus autoComplete="off" spellCheck={false} value={word} onChange={(e) => setWord(e.target.value)} />
      </label>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || word.trim() !== props.word}>
          {busy ? (props.doing ?? props.action) : props.action}
        </button>
        <button type="button" className="btn-text" disabled={busy} onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
