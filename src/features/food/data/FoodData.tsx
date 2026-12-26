// The data of Comida: bring things in, take everything out, copies and deletion. Files are chosen
// in the dialogs of the system. Workouts, islands and Aprender are never touched.
import { useState } from "react";
import type { FoodBackupChoice } from "../../../ipc/bindings/food/FoodBackupChoice";
import type { FoodDataFiles } from "../../../ipc/bindings/food/FoodDataFiles";
import type { FoodDataset } from "../../../ipc/bindings/food/FoodDataset";
import type { FoodFileFormat } from "../../../ipc/bindings/food/FoodFileFormat";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Confirm, moment, Saved } from "../../../shared/dataForms";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { ImportFood } from "./ImportFood";

export type Replaced = "restored" | "deleted";

const DATASETS: { id: FoodDataset; label: string; dated?: boolean }[] = [
  { id: "everything", label: "Todo, en un ZIP" },
  { id: "log", label: "Lo que has comido", dated: true },
  { id: "plans", label: "Lo planificado", dated: true },
  { id: "dishes", label: "Tus platos" },
  { id: "my_foods", label: "Tus alimentos" },
  { id: "all_foods", label: "Todos los alimentos" },
  { id: "targets", label: "Tus objetivos" },
];

export function FoodData({ onReplaced }: { onReplaced: (what: Replaced) => void }) {
  const { data, error } = useLoad(foodApi.getDataFiles);
  return (
    <section className="learn-data" aria-labelledby="food-data">
      <h2 id="food-data">Tus datos de Comida</h2>
      <Problem text={error} />
      <ImportFood />
      <Export />
      {data && <Copies files={data} onRestored={() => onReplaced("restored")} />}
      {data && <Delete files={data} onDeleted={() => onReplaced("deleted")} />}
    </section>
  );
}

/** Only the copies, before the setup: after deleting everything or on a new computer. */
export function FoodCopies({ onReplaced }: { onReplaced: (what: Replaced) => void }) {
  const { data, error } = useLoad(foodApi.getDataFiles);
  return (
    <div className="learn-data">
      <Problem text={error} />
      {data && <Copies files={data} empty onRestored={() => onReplaced("restored")} />}
    </div>
  );
}

function Export() {
  const [what, setWhat] = useState<FoodDataset>("everything");
  const [format, setFormat] = useState<FoodFileFormat>("csv");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [name, setName] = useState<string | null>(null);
  const { busy, error, act } = useAct();
  const dated = !!DATASETS.find((d) => d.id === what)?.dated;
  const half = dated && !!from !== !!to;
  return (
    <section>
      <h3>Exportar</h3>
      <p>El fichero lleva datos de salud sin cifrar: lo que comes, tus alergias y tus objetivos. Guárdalo donde solo lo veas tú.</p>
      <form
        className="mini-form"
        aria-label="Exportar"
        onSubmit={(e) => {
          e.preventDefault();
          void act(() => foodApi.exportData({ what, format, from: dated && from ? from : null, to: dated && to ? to : null }), setName);
        }}
      >
        <div className="pair">
          <label>
            Qué
            <select value={what} onChange={(e) => setWhat(e.target.value as FoodDataset)}>
              {DATASETS.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.label}
                </option>
              ))}
            </select>
          </label>
          {dated && (
            <>
              <label>
                Desde
                <input type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
              </label>
              <label>
                Hasta
                <input type="date" value={to} min={from || undefined} onChange={(e) => setTo(e.target.value)} />
              </label>
            </>
          )}
        </div>
        {dated && <p className="muted small">{half ? "Pon las dos fechas, o ninguna para exportarlo todo." : "Sin fechas sale todo. Lo anulado también sale, marcado."}</p>}
        {what !== "everything" && (
          <Picks
            label="Formato"
            value={format}
            onChange={setFormat}
            options={[
              { id: "csv", label: "Hoja de cálculo (CSV)" },
              { id: "json", label: "JSON" },
            ]}
          />
        )}
        <Problem text={error} />
        <Saved name={name} />
        <button type="submit" className="btn" disabled={busy || half}>
          Exportar
        </button>
      </form>
    </section>
  );
}

function Copies({ files: s, empty, onRestored }: { files: FoodDataFiles; empty?: boolean; onRestored: () => void }) {
  const [name, setName] = useState<string | null>(null);
  const [choice, setChoice] = useState<FoodBackupChoice | null>(null);
  const { busy, error, act } = useAct();
  return (
    <section>
      <h3>Copia de seguridad</h3>
      <p>Una copia guarda todo lo de Comida: platos, comidas de la semana, registros, objetivos y precios. Va sin cifrar.</p>
      <Problem text={error} />
      <Saved name={name} />
      {choice ? (
        <Confirm
          key={choice.choice}
          label={`Restaurar «${choice.name}»`}
          text={`Es del ${moment(choice.created_at)}. Comida quedará como estaba entonces, también las comidas de tu semana. Antes se guarda una copia de lo que tienes ahora.`}
          word={s.restore_word}
          action="Restaurar"
          onConfirm={(word) => foodApi.restoreBackup(choice.choice, word)}
          onDone={onRestored}
          onCancel={() => setChoice(null)}
        />
      ) : (
        <>
          <div className="row">
            {!empty && (
              <button type="button" className="btn" disabled={busy} onClick={() => void act(foodApi.createBackup, setName)}>
                Guardar una copia
              </button>
            )}
            <button type="button" className="btn" disabled={busy} onClick={() => void act(foodApi.pickBackup, setChoice)}>
              Restaurar una copia
            </button>
          </div>
          {s.copies.length > 0 && (
            <Fold summary={`Copias que ha hecho la app (${s.copies.length})`}>
              <ul className="rows">
                {s.copies.map((c) => (
                  <li key={c.name} className="row-line">
                    <span>
                      <b>{moment(c.created_at)}</b> {c.reason === "restore" ? "Antes de restaurar otra" : "Antes de borrar los datos"}
                    </span>
                    <button type="button" className="btn" disabled={busy} aria-label={`Restaurar la del ${moment(c.created_at)}`} onClick={() => void act(() => foodApi.openCopy(c.name), setChoice)}>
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

function Delete({ files: s, onDeleted }: { files: FoodDataFiles; onDeleted: () => void }) {
  const [asking, setAsking] = useState(false);
  const [keep, setKeep] = useState(true);
  return (
    <section>
      <h3>Borrar los datos de Comida</h3>
      <p>Se borran tus platos, registros, objetivos, alergias, precios y las comidas de tu semana. Tus entrenos, tus islas y Aprender quedan igual, y el fichero de Food OS no se toca.</p>
      {asking ? (
        <Confirm label="Borrar los datos de Comida" word={s.delete_words} action="Borrar todo" onConfirm={(words) => foodApi.deleteData(words, keep)} onDone={onDeleted} onCancel={() => setAsking(false)}>
          <label className="wk-check">
            <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />
            Guardar antes una copia en la app
          </label>
          {!keep && <p>También se borrarán las copias de Comida que ha hecho la app. Las de todo Plan OS siguen en Ajustes, Copias: bórralas allí si no quieres conservar nada.</p>}
        </Confirm>
      ) : (
        <button type="button" className="btn" onClick={() => setAsking(true)}>
          Borrar los datos…
        </button>
      )}
    </section>
  );
}
