import { useContext } from "react";
import { JotContext } from "./JotContext";

const KEY = /Mac/i.test(navigator.platform) ? "⌘J" : "Ctrl+J";

export function JotButton() {
  const jot = useContext(JotContext);
  return (
    <button type="button" className="btn" title={`Apuntar (${KEY})`} onClick={jot}>
      Apuntar
    </button>
  );
}
