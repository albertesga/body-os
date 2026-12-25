// A page of its own to go back to a copy when there is no app around: Plan OS cannot open its
// data, or it has just been installed.
import type { ReactNode } from "react";
import type { FullCopies } from "../../ipc/bindings/FullCopies";
import { Restore } from "./Restore";

export function RestorePage(props: { title: string; intro: ReactNode; info: FullCopies | undefined; onRestored: () => void; onBack?: () => void }) {
  return (
    <main className="fatal learn-data">
      <h1>{props.title}</h1>
      {props.intro}
      {props.info && <Restore info={props.info} onRestored={props.onRestored} />}
      {props.onBack && (
        <p>
          <button type="button" className="btn-text" onClick={props.onBack}>
            Atrás
          </button>
        </p>
      )}
    </main>
  );
}
