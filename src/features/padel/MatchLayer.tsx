// One padel match: when, against whom, how it went. The same form for a new one, for padel that was
// already in the plan and to add the result later.
import { useRef, useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { AppError } from "../../ipc/bindings/AppError";
import type { MatchOutcome } from "../../ipc/bindings/MatchOutcome";
import type { PadelMatch } from "../../ipc/bindings/PadelMatch";
import type { SetScore } from "../../ipc/bindings/SetScore";
import { hourText, parseHour } from "../../shared/dates";
import { Layer } from "../../shared/Layer";
import { useFirstError } from "../../shared/useFirstError";
import { OUTCOMES } from "./labels";
import { useMatch } from "./useMatch";

const MAX_SETS = 5;
const USUAL_SETS = 3;
const USUAL_MINUTES = 90;

type Row = { own: string; theirs: string };

/** `entryId`: padel of the calendar, with match data or without. Left out, a new match. */
export function MatchLayer(props: { today: string; entryId?: number; onDone: () => void; onClose: () => void }) {
  const { entryId, today } = props;
  const known = useMatch(entryId, today);
  return (
    <Layer label={entryId === undefined ? "Añadir partido" : "Partido"} onClose={props.onClose}>
      <div className="page page-pad match-page">
        <h1>{entryId === undefined ? "Añadir partido" : "Partido"}</h1>
        {known.error && (
          <p className="banner banner-error" role="alert">
            {known.error}
          </p>
        )}
        {known.data !== undefined && <MatchForm today={today} match={known.data} onDone={props.onDone} />}
      </div>
    </Layer>
  );
}

function MatchForm(props: { today: string; match: PadelMatch | null; onDone: () => void }) {
  const { match, today } = props;
  const [date, setDate] = useState(match?.date ?? today);
  const [hour, setHour] = useState(match?.start_min == null ? "" : hourText(match.start_min));
  const [minutes, setMinutes] = useState(String(match?.duration_min ?? USUAL_MINUTES));
  const [opponents, setOpponents] = useState(match?.opponents ?? "");
  const [description, setDescription] = useState(match?.description ?? "");
  const [outcome, setOutcome] = useState<MatchOutcome | null>(match?.result?.outcome ?? null);
  const [sets, setSets] = useState<Row[]>(() => {
    const rows = (match?.result?.sets ?? []).map((s) => ({ own: String(s.own), theirs: String(s.theirs) }));
    while (rows.length < USUAL_SETS) rows.push({ own: "", theirs: "" });
    return rows;
  });
  const [error, setError] = useState<AppError>();
  const [halfSet, setHalfSet] = useState<number>();
  const [busy, setBusy] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  useFirstError(form, error);

  const future = date > today;
  const typed = sets.some((s) => s.own !== "" || s.theirs !== "");
  const hasResult = typed || outcome !== null;
  const fail = (field: string, message: string) => setError({ kind: "validation", field, message });

  const save = async () => {
    setHalfSet(undefined);
    if (!date) return fail("date", "Elige un día.");
    // A half-typed hour reads as empty: the browser is the one that knows.
    const start = parseHour(hour);
    if (start === null && form.current?.querySelector<HTMLInputElement>('input[type="time"]')?.validity.badInput) return fail("start_min", "Completa la hora o déjala vacía.");
    const length = Number(minutes);
    if (minutes.trim() === "" || !Number.isInteger(length) || length < 15 || length > 600) return fail("duration_min", "La duración debe estar entre 15 minutos y 10 horas.");
    const scores: SetScore[] = [];
    if (!future)
      for (const [i, s] of sets.entries()) {
        if (s.own === "" && s.theirs === "") continue;
        const [own, theirs] = [Number(s.own), Number(s.theirs)];
        if (s.own === "" || s.theirs === "" || !Number.isInteger(own) || !Number.isInteger(theirs) || own < 0 || theirs < 0) {
          setHalfSet(i);
          return fail("sets", `Escribe los juegos de las dos parejas en el set ${i + 1}.`);
        }
        scores.push({ own, theirs });
      }
    setBusy(true);
    setError(undefined);
    try {
      await api.savePadelMatch(
        {
          calendar_entry_id: match?.calendar_entry_id ?? null,
          date,
          start_min: start,
          duration_min: length,
          opponents: opponents.trim() || null,
          description: description.trim() || null,
          result: !future && hasResult ? { outcome: scores.length > 0 ? null : outcome, sets: scores } : null,
        },
        today,
      );
      props.onDone();
    } catch (e) {
      setError(isAppError(e) ? e : { kind: "internal", field: null, message: errorMessage(e) });
      setBusy(false);
    }
  };
  const remove = async () => {
    if (!match) return;
    setBusy(true);
    try {
      await api.deletePadelMatch(match.calendar_entry_id);
      props.onDone();
    } catch (e) {
      setError({ kind: "internal", field: null, message: errorMessage(e) });
      setBusy(false);
      setDeleting(false);
    }
  };
  const setGames = (i: number, side: keyof Row, value: string) => setSets(sets.map((s, k) => (k === i ? { ...s, [side]: value } : s)));
  const invalid = (field: string) => (error?.field === field ? { "aria-invalid": true, "aria-describedby": `match-error-${field}` } : {});
  const problem = (field: string) =>
    error?.field === field && (
      <p className="field-error" id={`match-error-${field}`} role="alert">
        {error.message}
      </p>
    );
  const OWN_FIELD = ["date", "start_min", "duration_min", "opponents", "description", ...(future ? [] : ["sets", "result"])];

  return (
    <form
      ref={form}
      className="match-form"
      aria-label="Datos del partido"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="match-when">
        <div>
          <label>
            Día
            <input type="date" value={date} onChange={(e) => setDate(e.target.value)} {...invalid("date")} />
          </label>
          {problem("date")}
        </div>
        <div>
          <label>
            Hora (opcional)
            <input type="time" value={hour} onChange={(e) => setHour(e.target.value)} {...invalid("start_min")} />
          </label>
          {problem("start_min")}
        </div>
        <div>
          <label>
            Minutos
            <input type="number" min={15} max={600} step={15} value={minutes} onChange={(e) => setMinutes(e.target.value)} {...invalid("duration_min")} />
          </label>
          {problem("duration_min")}
        </div>
      </div>
      <div>
        <label>
          Rivales (opcional)
          <input value={opponents} maxLength={120} placeholder="Contra quién juegas" onChange={(e) => setOpponents(e.target.value)} {...invalid("opponents")} />
        </label>
        {problem("opponents")}
      </div>
      <div>
        <label>
          Descripción (opcional)
          <textarea rows={2} maxLength={500} value={description} placeholder="Con quién, dónde, cómo fue…" onChange={(e) => setDescription(e.target.value)} {...invalid("description")} />
        </label>
        {problem("description")}
      </div>
      {future ? (
        <p className="muted">{hasResult ? "Al guardarlo en un día futuro se quita el resultado." : "El resultado se añade desde el día del partido."}</p>
      ) : (
        <fieldset className="choice match-result">
          <legend>Resultado (opcional)</legend>
          <div className="match-sides" aria-hidden="true">
            <span>Vosotros</span>
            <span>Rivales</span>
          </div>
          <ol className="match-sets">
            {sets.map((s, i) => (
              <li key={i}>
                <span aria-hidden="true">Set {i + 1}</span>
                {(["own", "theirs"] as const).map((side) => (
                  <input
                    key={side}
                    type="number"
                    inputMode="numeric"
                    min={0}
                    max={30}
                    aria-label={`Set ${i + 1}, ${side === "own" ? "vosotros" : "rivales"}`}
                    value={s[side]}
                    onChange={(e) => setGames(i, side, e.target.value)}
                    {...(halfSet === undefined || (halfSet === i && s[side] === "") ? invalid("sets") : {})}
                  />
                ))}
              </li>
            ))}
          </ol>
          {problem("sets")}
          {typed ? (
            <p className="muted">Quién ganó sale de los sets.</p>
          ) : (
            <>
              <p>O elige solo cómo acabó:</p>
              <div className="choice-row">
                {OUTCOMES.map((o) => (
                  <button key={o.id} type="button" aria-pressed={outcome === o.id} onClick={() => setOutcome(outcome === o.id ? null : o.id)}>
                    {o.label}
                  </button>
                ))}
              </div>
            </>
          )}
          {problem("result")}
          <div className="row">
            {sets.length < MAX_SETS && (
              <button type="button" className="btn-text" onClick={() => setSets([...sets, { own: "", theirs: "" }])}>
                Añadir otro set
              </button>
            )}
            {hasResult && (
              <button
                type="button"
                className="btn-text"
                onClick={() => {
                  setOutcome(null);
                  setSets(Array.from({ length: USUAL_SETS }, () => ({ own: "", theirs: "" })));
                }}
              >
                Quitar el resultado
              </button>
            )}
          </div>
        </fieldset>
      )}
      {error && !OWN_FIELD.includes(error.field ?? "") && (
        <p className="banner banner-error" role="alert">
          {error.message}
        </p>
      )}
      {deleting ? (
        <div className="banner banner-warn confirm" role="alertdialog" aria-label="Confirmar borrar">
          <p>¿Borrar este partido? También se quita de tu plan y de la semana. No se puede deshacer.</p>
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" autoFocus onClick={() => setDeleting(false)}>
              Cancelar
            </button>
            <button type="button" className="btn btn-primary btn-danger" disabled={busy} onClick={() => void remove()}>
              Borrar partido
            </button>
          </div>
        </div>
      ) : (
        <div className="row match-actions">
          <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
            Guardar
          </button>
          {match?.saved && (
            <button type="button" className="btn btn-ghost btn-danger" onClick={() => setDeleting(true)}>
              Borrar
            </button>
          )}
        </div>
      )}
    </form>
  );
}
