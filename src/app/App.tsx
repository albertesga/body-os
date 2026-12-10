import { useEffect, useState } from "react";
import { api, errorMessage } from "../ipc/api";
import type { UserProfile } from "../ipc/bindings/UserProfile";
import { BodyMapScreen } from "../features/body-map/BodyMapScreen";
import { OnboardingWizard } from "../features/onboarding/OnboardingWizard";
import { SettingsScreen } from "../features/settings/SettingsScreen";

type State =
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "onboarding" }
  | { kind: "ready"; profile: UserProfile; screen: "map" | "settings" };

export function App() {
  const [state, setState] = useState<State>({ kind: "loading" });

  useEffect(() => {
    api.getUserProfile().then(
      (profile) => setState(profile ? { kind: "ready", profile, screen: "map" } : { kind: "onboarding" }),
      (e) => setState({ kind: "error", message: errorMessage(e) }),
    );
  }, []);

  if (state.kind === "loading") return <p className="loading">Cargando…</p>;
  if (state.kind === "error")
    return (
      <main className="fatal" role="alert">
        <h1>No se puede abrir Body OS</h1>
        <p>{state.message}</p>
      </main>
    );
  if (state.kind === "onboarding")
    return <OnboardingWizard onComplete={(profile) => setState({ kind: "ready", profile, screen: "map" })} />;

  const go = (screen: "map" | "settings") => setState({ ...state, screen });
  return (
    <div className="shell">
      <header className="topbar">
        <span className="brand">
          Body<span>OS</span>
        </span>
        <nav aria-label="Principal">
          <button type="button" className="nav-btn" aria-current={state.screen === "map" ? "page" : undefined} onClick={() => go("map")}>
            Mapa
          </button>
          <button type="button" className="nav-btn" aria-current={state.screen === "settings" ? "page" : undefined} onClick={() => go("settings")}>
            Ajustes
          </button>
        </nav>
        <span className="greeting muted">Hola, {state.profile.display_name}</span>
      </header>
      {state.screen === "map" ? (
        <BodyMapScreen />
      ) : (
        <SettingsScreen
          profile={state.profile}
          onSaved={(profile) => setState({ kind: "ready", profile, screen: "settings" })}
          onClose={() => go("map")}
        />
      )}
    </div>
  );
}
