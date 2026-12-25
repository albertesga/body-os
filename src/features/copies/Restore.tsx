// Going back to a copy of everything: one of the app or a file of the user. It is the same in the
// settings, in the setup of a new computer and when Plan OS cannot open its data.
import { useState } from "react";
import { api } from "../../ipc/api";
import type { FullCopies } from "../../ipc/bindings/FullCopies";
import type { FullCopyChoice } from "../../ipc/bindings/FullCopyChoice";
import { Problem, useAct } from "../../shared/bits";
import { Confirm, moment } from "../../shared/dataForms";
import { formatBytes } from "../../shared/units";
import { contentsText, missingFrom, partsText } from "./labels";

const WHY = { update: "Antes de actualizar Plan OS", restore: "Antes de restaurar otra" };

function choiceText(c: FullCopyChoice): string {
  const missing = missingFrom(c.parts);
  const left = missing.length > 0 ? ` No lleva ${partsText(missing)}: se queda como está.` : "";
  const media = c.media.files === 0 ? " No lleva fotos ni vídeos." : "";
  return `Es del ${moment(c.created_at)} y lleva ${contentsText(c.parts, c.media)}.${left}${media} Lo que trae sustituye a lo que tienes ahora, no se suma. Antes se guarda una copia de lo que hay, por si quieres volver.`;
}

export function Restore({ info, onRestored }: { info: FullCopies; onRestored: () => void }) {
  const [choice, setChoice] = useState<FullCopyChoice | null>(null);
  /** The app is closing to open again with the data of the copy. */
  const [closing, setClosing] = useState(false);
  const { busy, error, act } = useAct();
  if (closing) return <p role="status">Copia restaurada. Plan OS se cierra y se vuelve a abrir solo.</p>;
  if (choice)
    return (
      <Confirm
        key={choice.choice}
        label={`Restaurar «${choice.name}»`}
        text={choiceText(choice)}
        word={info.restore_word}
        action="Restaurar"
        doing="Restaurando…"
        onConfirm={async (word) => {
          const { restarting } = await api.restoreFullCopy(choice.choice, word);
          if (restarting) setClosing(true);
          else onRestored();
        }}
        onDone={() => {}}
        onCancel={() => setChoice(null)}
      />
    );
  return (
    <>
      <Problem text={error} />
      <button type="button" className="btn" disabled={busy} onClick={() => void act(api.pickFullCopy, setChoice)}>
        {busy ? "Comprobando la copia…" : "Elegir una copia"}
      </button>
      {info.copies.length > 0 && (
        <div className="app-copies">
          <h3 id="app-copies">Copias que ha guardado la app</h3>
          <ul className="rows" aria-labelledby="app-copies">
            {info.copies.map((c) => (
              <li key={c.name} className="row-line">
                <span>
                  <b>{moment(c.created_at)}</b> {WHY[c.reason]} · {formatBytes(c.bytes)}
                </span>
                <button type="button" className="btn" disabled={busy} aria-label={`Restaurar la del ${moment(c.created_at)}`} onClick={() => void act(() => api.openFullCopy(c.name), setChoice)}>
                  Restaurar
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </>
  );
}
