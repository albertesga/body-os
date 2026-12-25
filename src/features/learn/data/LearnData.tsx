// The data of Aprender: bring cards in, take everything out, copies and deletion. Files are
// chosen in the dialogs of the system and nothing here touches workouts, meals or islands. The
// study sessions of the week are data of Aprender.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { BackupChoice } from "../../../ipc/bindings/learn/BackupChoice";
import type { DataFormat } from "../../../ipc/bindings/learn/DataFormat";
import type { DataStatus } from "../../../ipc/bindings/learn/DataStatus";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../bits";
import { ImportCards } from "./ImportCards";

const status = () => tools.getDataStatus();
const FORMATS: { id: DataFormat; label: string }[] = [
  { id: "cards", label: "Las tarjetas, para importarlas en otro sitio (JSON)" },
  { id: "markdown", label: "Las tarjetas, para leerlas (Markdown)" },
  { id: "csv", label: "Todo, en tablas para una hoja de cálculo (CSV)" },
  { id: "json", label: "Todo, en un solo fichero (JSON)" },
];
/** "24 de diciembre de 2026, 13:20", in the time of the user. */
const moment = (iso: string) => new Date(iso).toLocaleString("es-ES", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });

export function LearnData({ state, onReplaced }: { state: LearnState; onReplaced: (what: "restored" | "deleted") => void }) {
  const load = useLoad(status);
  return (
    <section className="learn-data" aria-labelledby="learn-data">
      <h2 id="learn-data">Tus datos de Aprender</h2>
      <Problem text={load.error} />
      <ImportCards domains={state.domains} />
      <Export />
      {load.data && <Copies status={load.data} onRestored={() => onReplaced("restored")} />}
      {load.data && <Delete status={load.data} onDeleted={() => onReplaced("deleted")} />}
    </section>
  );
}

/** Only the copies, before the setup: there is nothing else to take out or delete. */
export function LearnCopies({ onReplaced }: { onReplaced: (what: "restored") => void }) {
  const load = useLoad(status);
  return (
    <div className="learn-data">
      <Problem text={load.error} />
      {load.data && <Copies status={load.data} empty onRestored={() => onReplaced("restored")} />}
    </div>
  );
}

const Saved = ({ name }: { name: string | null }) =>
  name ? (
    <p className="banner banner-ok" role="status">
      Guardado como «{name}».
    </p>
  ) : null;

function Export() {
  const [format, setFormat] = useState<DataFormat>("cards");
  const [name, setName] = useState<string | null>(null);
  const { busy, error, act } = useAct();
  return (
    <section>
      <h3>Exportar</h3>
      <Problem text={error} />
      <Saved name={name} />
      <div className="row">
        <select aria-label="Qué exportar" value={format} onChange={(e) => setFormat(e.target.value as DataFormat)}>
          {FORMATS.map((f) => (
            <option key={f.id} value={f.id}>
              {f.label}
            </option>
          ))}
        </select>
        <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.exportData(format), setName)}>
          Exportar
        </button>
      </div>
    </section>
  );
}

function Copies({ status: s, empty, onRestored }: { status: DataStatus; empty?: boolean; onRestored: () => void }) {
  const [name, setName] = useState<string | null>(null);
  const [choice, setChoice] = useState<BackupChoice | null>(null);
  const { busy, error, act } = useAct();
  return (
    <section>
      <h3>Copia de seguridad</h3>
      <p>Una copia lo guarda todo: tarjetas, repasos, vídeos y metas. Los vídeos de tu ordenador no van dentro.</p>
      <Problem text={error} />
      <Saved name={name} />
      {choice ? (
        <Confirm
          key={choice.choice}
          label={`Restaurar «${choice.name}»`}
          text={`Es del ${moment(choice.createdAt)}. Aprender quedará como estaba entonces, también las sesiones de estudio de tu semana. Antes se guarda una copia de lo que tienes ahora.`}
          word={s.restoreWord}
          action="Restaurar"
          onConfirm={(word) => tools.restoreBackup(choice.choice, word)}
          onDone={onRestored}
          onCancel={() => setChoice(null)}
        />
      ) : (
        <>
          <div className="row">
            {!empty && (
              <button type="button" className="btn" disabled={busy} onClick={() => void act(tools.createBackup, setName)}>
                Guardar una copia
              </button>
            )}
            <button type="button" className="btn" disabled={busy} onClick={() => void act(tools.pickBackup, setChoice)}>
              Restaurar una copia
            </button>
          </div>
          {s.copies.length > 0 && (
            <Fold summary={`Copias que ha hecho la app (${s.copies.length})`}>
              <ul className="rows">
                {s.copies.map((c) => (
                  <li key={c.name} className="row-line">
                    <span>
                      <b>{moment(c.createdAt)}</b> {c.reason === "restore" ? "Antes de restaurar otra" : "Antes de borrar los datos"}
                    </span>
                    <button type="button" className="btn" disabled={busy} aria-label={`Restaurar la del ${moment(c.createdAt)}`} onClick={() => void act(() => tools.openCopy(c.name), setChoice)}>
                      Restaurar
                    </button>
                  </li>
                ))}
              </ul>
            </Fold>
          )}
        </>
      )}
    </section>
  );
}

function Delete({ status: s, onDeleted }: { status: DataStatus; onDeleted: () => void }) {
  const [asking, setAsking] = useState(false);
  const [keep, setKeep] = useState(true);
  return (
    <section>
      <h3>Borrar los datos de Aprender</h3>
      <p>Se borran tus tarjetas, repasos, fuentes, notas y metas. También las sesiones de estudio de tu semana. Tus entrenos, tus comidas y tus islas quedan igual.</p>
      {asking ? (
        <Confirm
          label="Borrar los datos de Aprender"
          word={s.deleteWords}
          action="Borrar todo"
          onConfirm={(words) => tools.deleteData(words, keep)}
          onDone={onDeleted}
          onCancel={() => setAsking(false)}
        >
          <label className="wk-check">
            <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />
            Guardar antes una copia en la app
          </label>
          {!keep && <p>También se borrarán las copias que ha hecho la app. No se podrá recuperar nada.</p>}
        </Confirm>
      ) : (
        <button type="button" className="btn" onClick={() => setAsking(true)}>
          Borrar los datos…
        </button>
      )}
    </section>
  );
}

function Confirm(props: {
  label: string;
  text?: string;
  word: string;
  action: string;
  onConfirm: (word: string) => Promise<unknown>;
  onDone: () => void;
  onCancel: () => void;
  children?: React.ReactNode;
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
          {props.action}
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
