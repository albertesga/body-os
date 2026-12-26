import { useMemo, useRef, useState } from "react";
import { api } from "../../ipc/api";
import type { SyncReport } from "../../ipc/bindings/SyncReport";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { CalendarPanel } from "../calendar/CalendarPanel";
import { formFromProfile, STEPS, type FieldErrors, type ProfileForm, type StepId } from "../onboarding/form";
import { STEP_COMPONENTS } from "../onboarding/steps";
import { useSaveProfile } from "../onboarding/useSaveProfile";
import { useFirstError } from "../../shared/useFirstError";
import { useLoad } from "../../shared/useLoad";
import { CopiesPanel } from "../copies/CopiesPanel";
import { FoodSettingsPanel } from "./FoodSettingsPanel";
import { ImageCreditsPanel } from "./ImageCreditsPanel";
import { LearnSettingsPanel } from "./LearnSettingsPanel";
import { TrainingSettingsPanel } from "./TrainingSettingsPanel";
import { VideoSettings } from "./VideoSettings";

type Section = StepId | "training" | "food" | "learn" | "calendar" | "copies" | "credits";

/** The sections, under the same names as the main menu. */
const GROUPS: { id: string; name: string; sections: Section[] }[] = [
  { id: "settings-body", name: "Cuerpo", sections: ["equipment", "goals", "availability", "training"] },
  { id: "settings-modules", name: "Comida y estudio", sections: ["food", "learn"] },
  { id: "settings-app", name: "La app", sections: ["calendar", "copies", "credits"] },
];
const TITLES: Partial<Record<Section, string>> = { training: "Entrenamiento", food: "Comida", learn: "Aprender", calendar: "Calendario", copies: "Copias", credits: "Créditos" };
const titleOf = (id: Section) => TITLES[id] ?? STEPS.find((s) => s.id === id)?.title;

export function SettingsScreen(props: {
  profile: UserProfile;
  today: string;
  initialSection?: "calendar" | "credits" | "food" | "learn";
  onSaved: (p: UserProfile) => void;
  /** What a sync asked for here did. */
  onSync: (r: SyncReport) => void;
  onOpenImports?: () => void;
  /** All the data are other ones. */
  onRestored: () => void;
  onClose: () => void;
}) {
  const [form, setForm] = useState<ProfileForm>(() => formFromProfile(props.profile));
  const [section, setSection] = useState<Section>(props.initialSection ?? "profile");
  const [errors, setErrors] = useState<FieldErrors>({});
  const [banner, setBanner] = useState<{ kind: "ok" | "error"; text: string }>();
  const { save, saving } = useSaveProfile();
  const body = useRef<HTMLFormElement>(null);
  useFirstError(body, errors);
  const library = useLoad(api.getExerciseLibrary);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);
  const step = STEPS.find((s) => s.id === section);
  const Body = section === "training" || section === "food" || section === "learn" || section === "calendar" || section === "copies" || section === "credits" ? null : STEP_COMPONENTS[section];

  async function onSave() {
    setBanner(undefined);
    const result = await save(form);
    if (result.ok) {
      setErrors({});
      setForm(formFromProfile(result.profile));
      setBanner({ kind: "ok", text: "Cambios guardados." });
      props.onSaved(result.profile);
      return;
    }
    if (result.step) setSection(result.step);
    setErrors(result.errors);
    setBanner({ kind: "error", text: result.message ?? "Revisa los campos marcados." });
  }

  const tab = (id: Section) => (
    <button key={id} type="button" className="settings-tab" aria-current={section === id ? "page" : undefined} onClick={() => setSection(id)}>
      {titleOf(id)}
    </button>
  );

  return (
    <main className="settings">
      <header className="page-head">
        <h1>Ajustes</h1>
      </header>
      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Secciones">
          {tab("profile")}
          {GROUPS.map((g) => (
            <div key={g.id} className="settings-group" role="group" aria-labelledby={g.id}>
              <p id={g.id}>{g.name}</p>
              {g.sections.map(tab)}
              {g.id === "settings-body" && props.onOpenImports && (
                <button type="button" className="settings-tab" onClick={props.onOpenImports}>
                  Importar datos
                </button>
              )}
            </div>
          ))}
        </nav>
        {section === "calendar" ? (
          <CalendarPanel today={props.today} onReport={props.onSync} />
        ) : section === "credits" ? (
          <ImageCreditsPanel />
        ) : section === "food" ? (
          <FoodSettingsPanel />
        ) : section === "learn" ? (
          <LearnSettingsPanel />
        ) : section === "copies" ? (
          <CopiesPanel onRestored={props.onRestored} />
        ) : Body === null ? (
          <div>
            <TrainingSettingsPanel />
            <VideoSettings />
          </div>
        ) : (
          <form
            ref={body}
            className="settings-body"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void onSave();
            }}
          >
            <h2>{step?.title}</h2>
            <Body form={form} errors={errors} onChange={setForm} byId={byId} />
            <footer className="settings-actions">
              {banner && (
                <p className={`banner banner-${banner.kind}`} role={banner.kind === "error" ? "alert" : "status"}>
                  {banner.text}
                </p>
              )}
              <button type="button" className="btn btn-ghost" onClick={props.onClose} disabled={saving}>
                Cancelar
              </button>
              <button type="submit" className="btn btn-primary" disabled={saving}>
                {saving ? "Guardando…" : "Guardar cambios"}
              </button>
            </footer>
          </form>
        )}
      </div>
    </main>
  );
}
