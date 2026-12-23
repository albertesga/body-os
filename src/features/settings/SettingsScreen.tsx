import { useState } from "react";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { formFromProfile, STEPS, type FieldErrors, type ProfileForm, type StepId } from "../onboarding/form";
import { STEP_COMPONENTS } from "../onboarding/steps";
import { useSaveProfile } from "../onboarding/useSaveProfile";
import { ImageCreditsPanel } from "./ImageCreditsPanel";
import { TrainingSettingsPanel } from "./TrainingSettingsPanel";
import { VideoSettings } from "./VideoSettings";

type Section = StepId | "training" | "credits";
const TITLES: Partial<Record<Section, string>> = { training: "Entrenamiento", credits: "Créditos" };

export function SettingsScreen(props: {
  profile: UserProfile;
  initialSection?: "credits";
  onSaved: (p: UserProfile) => void;
  onOpenImports?: () => void;
  onClose: () => void;
}) {
  const [form, setForm] = useState<ProfileForm>(() => formFromProfile(props.profile));
  const [section, setSection] = useState<Section>(props.initialSection ?? "profile");
  const [errors, setErrors] = useState<FieldErrors>({});
  const [banner, setBanner] = useState<{ kind: "ok" | "error"; text: string }>();
  const { save, saving } = useSaveProfile();
  const Body = section === "training" || section === "credits" ? null : STEP_COMPONENTS[section];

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
      <header className="settings-head">
        <div>
          <h1>{TITLES[section] ?? "Tu perfil"}</h1>
        </div>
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
        {section === "credits" ? (
          <ImageCreditsPanel />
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
          <Body form={form} errors={errors} onChange={setForm} />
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
