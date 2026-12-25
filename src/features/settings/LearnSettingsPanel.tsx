// The answers of the setup of Aprender, to change them, the daily limits and the own domains.
// Cards and history never change from here.
import { useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { Settings } from "../../ipc/bindings/learn/Settings";
import type { StudySettings } from "../../ipc/bindings/learn/StudySettings";
import { useFirstError } from "../../shared/useFirstError";
import { useLoad } from "../../shared/useLoad";
import { ProfileFields, profileErrors } from "../learn/ProfileFields";
import { LearnCopies, LearnData } from "../learn/data/LearnData";
import { CardTypes } from "../learn/organize/CardTypes";
import { useLearnState } from "../learn/useLearnState";
import { Parts } from "./Parts";

type Banner = { kind: "ok" | "error"; text: string };
const Note = ({ banner }: { banner?: Banner }) =>
  banner ? (
    <p className={`banner banner-${banner.kind}`} role={banner.kind === "error" ? "alert" : "status"}>
      {banner.text}
    </p>
  ) : null;

export function LearnSettingsPanel() {
  const { data, error, reload } = useLearnState();
  /** Restoring or deleting changes everything below, which is read again. */
  const [replaced, setReplaced] = useState<{ times: number; text: string }>({ times: 0, text: "" });
  const notice = replaced.text && (
    <p className="banner banner-ok" role="status">
      {replaced.text}
    </p>
  );
  if (error)
    return (
      <p className="banner banner-error" role="alert">
        {error}
      </p>
    );
  const onReplaced = (what: "restored" | "deleted") => {
    setReplaced((r) => ({ times: r.times + 1, text: what === "restored" ? "Copia restaurada. Lo que tenías antes está en las copias de la app." : "Los datos de Aprender se han borrado." }));
    reload();
  };
  if (!data) return <p className="loading">Cargando…</p>;
  if (data.status !== "ready" || !data.settings)
    return (
      <div className="settings-body">
        {notice}
        <p>{data.message ?? "Aprender todavía no está configurado. Ábrelo desde Camino."}</p>
        {/* A copy can also be brought back after deleting everything, or on a new computer. */}
        {data.status === "needs_setup" && <LearnCopies key={replaced.times} onReplaced={onReplaced} />}
      </div>
    );
  return (
    <div className="settings-body">
      <h2>Aprender</h2>
      {notice}
      <Parts
        label="Apartados de Aprender"
        version={replaced.times}
        parts={[
          { id: "study", label: "Estudio", body: <Profile state={data} settings={data.settings} /> },
          {
            id: "cards",
            label: "Repasos y tarjetas",
            body: (
              <>
                <Limits />
                <CardTypes state={data} />
              </>
            ),
          },
          { id: "data", label: "Datos", body: <LearnData state={data} onReplaced={onReplaced} /> },
        ]}
      />
    </div>
  );
}

function Profile(props: { state: LearnState; settings: StudySettings }) {
  const [domains, setDomains] = useState(props.state.domains);
  const [form, setForm] = useState(props.settings);
  const [banner, setBanner] = useState<Banner>();
  /** How many times it was saved with something missing. */
  const [tries, setTries] = useState(0);
  const body = useRef<HTMLFormElement>(null);
  useFirstError(body, tries);
  const [busy, setBusy] = useState(false);
  const missing = profileErrors(form);
  const save = async () => {
    if (missing) {
      setTries((n) => n + 1);
      return setBanner({ kind: "error", text: "Revisa lo marcado." });
    }
    setBusy(true);
    try {
      await api.saveLearnProfile(form);
      setBanner({ kind: "ok", text: "Cambios guardados." });
    } catch (e) {
      setBanner({ kind: "error", text: errorMessage(e) });
    }
    setBusy(false);
  };
  return (
    <>
      <form
        ref={body}
        aria-label="Aprender"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <ProfileFields
          more
          domains={domains}
          value={form}
          errors={tries > 0 ? missing : null}
          onChange={(next) => {
            setForm(next);
            setBanner(undefined);
          }}
        />
        <footer className="settings-actions">
          <Note banner={banner} />
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? "Guardando…" : "Guardar cambios"}
          </button>
        </footer>
      </form>
      <NewDomain
        onCreated={(next) => {
          // It joins the others at the end; it is studied once it is saved.
          const fresh = next.domains.find((d) => !domains.some((x) => x.id === d.id));
          setDomains(next.domains);
          if (fresh) setForm((f) => ({ ...f, domains: [...f.domains, fresh.id] }));
        }}
      />
    </>
  );
}

function NewDomain(props: { onCreated: (next: LearnState) => void }) {
  const [name, setName] = useState("");
  const [banner, setBanner] = useState<Banner>();
  const [busy, setBusy] = useState(false);
  const create = async () => {
    setBusy(true);
    try {
      props.onCreated(await api.createLearnDomain(name.trim()));
      setBanner({ kind: "ok", text: `«${name.trim()}» ya está en la lista. Guarda los cambios para empezar a estudiarlo.` });
      setName("");
    } catch (e) {
      setBanner({ kind: "error", text: errorMessage(e) });
    }
    setBusy(false);
  };
  return (
    <form
      aria-label="Tema propio"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void create();
      }}
    >
      <h3>Añade un tema tuyo</h3>
      <p>Sin camino hecho: lo llenas con tus tarjetas.</p>
      <div className="row">
        <input className="text-input" aria-label="Nombre del tema" value={name} maxLength={60} placeholder="Fotografía" onChange={(e) => setName(e.target.value)} />
        <button type="submit" className="btn" disabled={busy || !name.trim()}>
          Añadir
        </button>
      </div>
      <Note banner={banner} />
    </form>
  );
}

/** How much the reviews can ask for in a day. */
function Limits() {
  const load = useLoad(api.getReviewSettings);
  if (load.error) return <Note banner={{ kind: "error", text: load.error }} />;
  return load.data ? <LimitsForm stored={load.data} /> : null;
}

function LimitsForm({ stored }: { stored: Settings }) {
  const [reviews, setReviews] = useState(String(stored.maxReviewsPerDay));
  const [fresh, setFresh] = useState(String(stored.newPerDay));
  const [banner, setBanner] = useState<Banner>();
  const [busy, setBusy] = useState(false);
  const whole = (text: string) => (/^\d+$/.test(text.trim()) ? Number(text) : null);
  const save = async () => {
    const [maxReviewsPerDay, newPerDay] = [whole(reviews), whole(fresh)];
    if (maxReviewsPerDay === null || newPerDay === null) return setBanner({ kind: "error", text: "Escribe números enteros." });
    setBusy(true);
    try {
      await api.saveReviewSettings({ ...stored, maxReviewsPerDay, newPerDay });
      setBanner({ kind: "ok", text: "Límites guardados." });
    } catch (e) {
      setBanner({ kind: "error", text: errorMessage(e) });
    }
    setBusy(false);
  };
  const field = (label: string, value: string, set: (v: string) => void) => (
    <label>
      {label}
      <input
        className="text-input"
        inputMode="numeric"
        value={value}
        onChange={(e) => {
          set(e.target.value);
          setBanner(undefined);
        }}
      />
    </label>
  );
  return (
    <form
      aria-label="Límites diarios"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <h3>Límites diarios</h3>
      <p>Lo que no cabe un día pasa a los siguientes, sin contar como retraso.</p>
      <div className="learn-limits">
        {field("Repasos al día, como mucho", reviews, setReviews)}
        {field("Preguntas nuevas al día, como mucho", fresh, setFresh)}
      </div>
      <footer className="settings-actions">
        <Note banner={banner} />
        <button type="submit" className="btn" disabled={busy}>
          Guardar límites
        </button>
      </footer>
    </form>
  );
}
