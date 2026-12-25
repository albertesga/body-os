import { useMemo, useState } from "react";
import { api } from "../../ipc/api";
import type { SyncReport } from "../../ipc/bindings/SyncReport";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { CalendarPanel } from "../calendar/CalendarPanel";
import { formFromProfile, STEPS, type FieldErrors, type ProfileForm, type StepId } from "../onboarding/form";
import { STEP_COMPONENTS } from "../onboarding/steps";
import { useSaveProfile } from "../onboarding/useSaveProfile";
import { useLoad } from "../../shared/useLoad";
import { FoodSettingsPanel } from "./FoodSettingsPanel";
import { ImageCreditsPanel } from "./ImageCreditsPanel";
import { LearnSettingsPanel } from "./LearnSettingsPanel";
import { TrainingSettingsPanel } from "./TrainingSettingsPanel";
import { VideoSettings } from "./VideoSettings";

type Section = StepId | "training" | "food" | "learn" | "calendar" | "credits";

export function SettingsScreen(props: {
  profile: UserProfile;
  today: string;
  initialSection?: "calendar" | "credits" | "food" | "learn";
  onSaved: (p: UserProfile) => void;
  /** What a sync asked for here did. */
  onSync: (r: SyncReport) => void;
  onOpenImports?: () => void;
  onClose: () => void;
}) {
  const [form, setForm] = useState<ProfileForm>(() => formFromProfile(props.profile));
  const [section, setSection] = useState<Section>(props.initialSection ?? "profile");
  const [errors, setErrors] = useState<FieldErrors>({});
  const [banner, setBanner] = useState<{ kind: "ok" | "error"; text: string }>();
  const { save, saving } = useSaveProfile();
  const library = useLoad(api.getExerciseLibrary);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);
  const step = STEPS.find((s) => s.id === section);
  const Body = section === "training" || section === "food" || section === "learn" || section === "calendar" || section === "credits" ? null : STEP_COMPONENTS[section];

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

  return (
    <main className="settings">
      <header className="page-head">
        <h1>Ajustes</h1>
      </header>
      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Secciones">
          {STEPS.map((s) => (
            <button
              key={s.id}
              type="button"
              className="settings-tab"
              aria-current={section === s.id ? "page" : undefined}
              onClick={() => setSection(s.id)}
            >
              {s.title}
            </button>
          ))}
          <button
            type="button"
            className="settings-tab"
            aria-current={section === "training" ? "page" : undefined}
            onClick={() => setSection("training")}
          >
            Entrenamiento
          </button>
          <button type="button" className="settings-tab" aria-current={section === "food" ? "page" : undefined} onClick={() => setSection("food")}>
            Comida
          </button>
          <button type="button" className="settings-tab" aria-current={section === "learn" ? "page" : undefined} onClick={() => setSection("learn")}>
            Aprender
          </button>
          <button type="button" className="settings-tab" aria-current={section === "calendar" ? "page" : undefined} onClick={() => setSection("calendar")}>
            Calendario
          </button>
          <button
            type="button"
            className="settings-tab"
            aria-current={section === "credits" ? "page" : undefined}
            onClick={() => setSection("credits")}
          >
            Créditos
          </button>
          {props.onOpenImports && (
            <button type="button" className="settings-tab" onClick={props.onOpenImports}>
              Importar datos
            </button>
          )}
        </nav>
        {section === "calendar" ? (
          <CalendarPanel today={props.today} onReport={props.onSync} />
        ) : section === "credits" ? (
          <ImageCreditsPanel />
        ) : section === "food" ? (
          <FoodSettingsPanel />
        ) : section === "learn" ? (
          <LearnSettingsPanel />
        ) : Body === null ? (
          <div>
            <TrainingSettingsPanel />
            <VideoSettings />
          </div>
        ) : (
          <form
            className="settings-body"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void onSave();
            }}
          >
            <h2>{step?.title}</h2>
            <Body form={form} errors={errors} onChange={setForm} byId={byId} />
            {banner && (
              <p className={`banner banner-${banner.kind}`} role={banner.kind === "error" ? "alert" : "status"}>
                {banner.text}
              </p>
            )}
            <footer className="settings-actions">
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
