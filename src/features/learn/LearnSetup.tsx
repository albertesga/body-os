// Setup of the learning module: one page with four questions, or the data of Learn OS when it
// is on this computer. Nothing is saved until the end.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { StudySettings } from "../../ipc/bindings/learn/StudySettings";
import { ProfileFields, profileErrors } from "./ProfileFields";

const NOTHING: StudySettings = { domains: [], englishLevel: null, dailyMinutes: 15, studyDays: [0, 1, 2, 3, 4], sessionMax: 45, timeSlot: null };

export function LearnSetup(props: { state: LearnState; onDone: (next: LearnState, adopted: boolean) => void }) {
  const { state } = props;
  const [form, setForm] = useState<StudySettings>(state.settings ?? NOTHING);
  const [tried, setTried] = useState(false);
  const [busy, setBusy] = useState<"adopt" | "save">();
  const [error, setError] = useState<{ of: "adopt" | "save"; text: string }>();
  const missing = profileErrors(form);

  const run = async (of: "adopt" | "save", op: () => Promise<LearnState>) => {
    setBusy(of);
    setError(undefined);
    try {
      props.onDone(await op(), of === "adopt");
    } catch (e) {
      setError({ of, text: errorMessage(e) });
      setBusy(undefined);
    }
  };
  const save = () => {
    setTried(true);
    if (!missing) void run("save", () => api.completeLearnSetup(form));
  };
  const problem = (of: "adopt" | "save") =>
    error?.of === of && (
      <p className="banner banner-error" role="alert">
        {error.text}
      </p>
    );
  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1>¿Qué quieres aprender?</h1>
      </header>
      {state.adoptable && (
        <>
          <section className="bring" data-domain="study" aria-label="Datos de Learn OS">
            <div>
              <b>Hemos encontrado tus datos de Learn OS</b>
              <p>Se copian tus tarjetas, tus repasos y tu plan. Learn OS se queda como está.</p>
            </div>
            <button type="button" className="btn btn-on btn-xl" disabled={!!busy} onClick={() => void run("adopt", api.adoptLearnData)}>
              {busy === "adopt" ? "Copiando…" : "Traer mis datos de Learn OS"}
            </button>
          </section>
          {problem("adopt")}
        </>
      )}
      <form
        aria-label="Empezar de cero"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        {state.adoptable && <p className="lead">O empieza de cero:</p>}
        <ProfileFields domains={state.domains} value={form} errors={tried ? missing : null} onChange={setForm} />
        {problem("save")}
        <button type="submit" className="btn btn-primary btn-xl" disabled={!!busy}>
          {busy === "save" ? "Guardando…" : "Empezar"}
        </button>
      </form>
    </main>
  );
}
