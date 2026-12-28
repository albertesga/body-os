// The calendar of the Mac in the settings: permission, which calendars are seen, the only one
// the app writes in, and what to do when the sync stops.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CalendarChoice } from "../../ipc/bindings/CalendarChoice";
import type { CalendarSyncInput } from "../../ipc/bindings/CalendarSyncInput";
import type { CalendarSyncState } from "../../ipc/bindings/CalendarSyncState";
import type { PauseAnswer } from "../../ipc/bindings/PauseAnswer";
import type { SyncReport } from "../../ipc/bindings/SyncReport";
import { useLoad } from "../../shared/useLoad";
import { instantText } from "../goals/labels";
import { PAUSE_TEXT } from "./labels";

const OWN_NAME = "Plan OS";
const choiceName = (c: CalendarChoice) => (c.account ? `${c.title} (${c.account})` : c.title);

/** What is chosen and not saved yet. It starts again with every saved state. */
function Choices(props: { state: CalendarSyncState; busy: boolean; onSave: (s: CalendarSyncInput) => void }) {
  const { calendars } = props.state;
  const [read, setRead] = useState(props.state.read_ids);
  const [study, setStudy] = useState(props.state.publish_study);
  const [meals, setMeals] = useState(props.state.publish_meals);
  const writable = calendars.filter((c) => c.writable);
  const own = writable.find((c) => c.title === OWN_NAME);
  /** Until something is chosen, the calendar made for the app comes chosen; nothing is written until it is saved. */
  const [target, setTarget] = useState(props.state.target_id ?? (props.state.read_ids.length === 0 ? (own?.id ?? null) : null));
  return (
    <form
      className="cal-form"
      onSubmit={(e) => {
        e.preventDefault();
        props.onSave({ read_ids: read.filter((id) => id !== target), target_id: target, publish_study: study, publish_meals: meals });
      }}
    >
      <label className="field">
        Calendario donde escribe Plan OS
        <select value={target ?? ""} onChange={(e) => setTarget(e.target.value || null)}>
          <option value="">Ninguno</option>
          {target && !writable.some((c) => c.id === target) && <option value={target}>El que elegiste, que ya no está</option>}
          {writable.map((c) => (
            <option key={c.id} value={c.id}>
              {choiceName(c)}
            </option>
          ))}
        </select>
      </label>
      <p className="small">
        {own
          ? `«${OWN_NAME}» es para esto: es el único calendario donde la app crea, cambia y borra eventos, y solo toca los suyos.`
          : `Usa uno solo para esto. Créalo en la web de Google Calendar (Otros calendarios, Crear un calendario), llámalo «${OWN_NAME}» y vuelve en unos minutos.`}
      </p>
      {props.state.target_id && target !== props.state.target_id && (
        <p className="small">
          <strong>Al guardar, los eventos de Plan OS se borran del calendario anterior{target ? " y pasan al nuevo" : ""}.</strong> Tu semana no cambia.
        </p>
      )}
      <fieldset className="cal-set">
        <legend>Además de tus islas y entrenos, publicar</legend>
        <label className="check">
          <input type="checkbox" checked={study} onChange={(e) => setStudy(e.target.checked)} /> Estudio
        </label>
        <label className="check">
          <input type="checkbox" checked={meals} onChange={(e) => setMeals(e.target.checked)} /> Comidas
        </label>
      </fieldset>
      <fieldset className="cal-set">
        <legend>Calendarios que se ven en la Semana</legend>
        {calendars
          .filter((c) => c.id !== target)
          .map((c) => (
            <label key={c.id} className="check">
              <input type="checkbox" checked={read.includes(c.id)} onChange={(e) => setRead(e.target.checked ? [...read, c.id] : read.filter((id) => id !== c.id))} />{" "}
              {choiceName(c)}
            </label>
          ))}
      </fieldset>
      <button type="submit" className="btn btn-primary" disabled={props.busy}>
        Guardar y sincronizar
      </button>
    </form>
  );
}

export function CalendarPanel(props: { today: string; onReport: (r: SyncReport) => void }) {
  const { today, onReport } = props;
  const loaded = useLoad(api.getCalendarSync);
  const [changed, setChanged] = useState<CalendarSyncState>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [leaving, setLeaving] = useState(false);
  /** Every state from Rust starts the choices again. */
  const [version, setVersion] = useState(0);
  const state = changed ?? loaded.data;

  const run = useCallback(async (job: () => Promise<CalendarSyncState | void>) => {
    setBusy(true);
    setError(undefined);
    try {
      const s = await job();
      if (s) {
        setChanged(s);
        setVersion((v) => v + 1);
      }
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  }, []);
  const report = async (r: SyncReport) => {
    onReport(r);
    return api.getCalendarSync();
  };
  const sync = async () => report(await api.syncCalendar(today, true));
  const answer = (a: PauseAnswer) => run(async () => report(await api.resolveCalendarPause(a, today)));
  const refreshed = async (s: CalendarSyncState) => {
    // The week shows other events, or none.
    onReport({ changed: true, notices: [], paused: s.paused, access_lost: s.connected && s.access !== "granted", error: null });
    return s;
  };
  const connect = () => run(async () => refreshed(await api.connectCalendar()));
  const disconnect = (removeEvents: boolean) =>
    run(async () => {
      const s = await refreshed(await api.disconnectCalendar(removeEvents));
      setLeaving(false);
      return s;
    });

  const failure = error ?? loaded.error;
  const lost = state?.connected === true && state.access !== "granted";
  return (
    <section className="cal-panel" aria-label="Calendario" aria-busy={busy}>
      <div className="row">
        <h2>Calendario</h2>
        <span className={`tag ${state?.connected && !lost ? "tag-verified" : ""}`}>{!state?.connected ? "Sin conectar" : lost ? "Sin permiso" : state.paused ? "En pausa" : "Conectado"}</span>
      </div>
      <p className="small muted">Google Calendar, iCloud y las demás cuentas de la app Calendario. La app no pide tu cuenta ni usa la red: lo hace macOS.</p>
      {failure && (
        <p className="banner banner-error" role="alert">
          {failure}
        </p>
      )}
      {!state ? (
        !failure && <p className="loading">Cargando…</p>
      ) : state.access === "unsupported" ? (
        <p>Solo funciona en un Mac con macOS 14 o posterior.</p>
      ) : state.access === "denied" ? (
        <>
          <p>macOS no deja leer el calendario. Abre Ajustes del Sistema, Privacidad y seguridad, Calendarios, y da acceso completo a Body OS, que es como macOS llama a esta app.</p>
          <div className="row">
            <button type="button" className="btn" disabled={busy} onClick={() => void connect()}>
              Volver a comprobar
            </button>
            {state.connected && (
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void disconnect(false)}>
                Desconectar
              </button>
            )}
          </div>
        </>
      ) : !state.connected || state.access !== "granted" ? (
        <>
          {lost ? (
            <p>macOS ha olvidado el permiso para leer tu calendario, algo que pasa al instalar otra versión de la app. Los calendarios que elegiste siguen guardados: da permiso y todo vuelve a como estaba.</p>
          ) : (
            <p>Tus eventos se ven en la Semana y tu plan aparece en Google Calendar. Si mueves uno allí, se mueve aquí. macOS te pedirá permiso.</p>
          )}
          <div className="row">
            <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void connect()}>
              {lost ? "Dar permiso" : "Conectar"}
            </button>
            {state.connected && (
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void disconnect(false)}>
                Desconectar
              </button>
            )}
          </div>
        </>
      ) : (
        <>
          {state.paused && (
            <div className="banner banner-warn" role="status">
              <p>{PAUSE_TEXT[state.paused]}</p>
              {state.paused === "events_missing" && (
                <div className="row">
                  <button type="button" className="btn" disabled={busy} onClick={() => void answer("publish_again")}>
                    Volver a publicarlos
                  </button>
                  <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void answer("take_off")}>
                    Quitarlos de la semana
                  </button>
                </div>
              )}
            </div>
          )}
          <Choices
            key={version}
            state={state}
            busy={busy}
            onSave={(s) =>
              void run(async () => {
                await refreshed(await api.saveCalendarSync(s));
                return sync();
              })
            }
          />
          <p className="small">
            {state.last_sync_at ? `Última sincronización: ${instantText(state.last_sync_at)}.` : "Aún sin sincronizar."} Lo que cambies en Google puede tardar unos 20 minutos en llegar al Mac. Para acortarlo, en la app Calendario abre Ajustes, Cuentas, y elige cada cuánto se actualiza.
          </p>
          {state.last_error && <p className="field-error small">Último error: {state.last_error}</p>}
          {leaving ? (
            <div className="banner banner-warn confirm" role="alertdialog" aria-label="Desconectar el calendario">
              <p>Tu semana se queda como está. ¿Qué hago con los eventos que Plan OS ha escrito en el calendario?</p>
              <div className="row">
                <button type="button" className="btn btn-ghost" autoFocus onClick={() => setLeaving(false)}>
                  Cancelar
                </button>
                <button type="button" className="btn" disabled={busy} onClick={() => void disconnect(false)}>
                  Dejarlos
                </button>
                <button type="button" className="btn" disabled={busy} onClick={() => void disconnect(true)}>
                  Borrarlos
                </button>
              </div>
            </div>
          ) : (
            <div className="row">
              <button type="button" className="btn" disabled={busy} onClick={() => void run(sync)}>
                Sincronizar ahora
              </button>
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => setLeaving(true)}>
                Desconectar
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );
}
