// The answers of the food setup, to change them. The daily target is in sight: another goal
// proposes another one, and nothing is saved until the button.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { FoodSettings } from "../../ipc/bindings/FoodSettings";
import type { FoodState } from "../../ipc/bindings/FoodState";
import { CookingFields, EatingFields, GoalFields, TargetFields } from "../food/SetupFields";
import { setupFrom, setupInput, typed, useTarget, type SetupForm } from "../food/setupForm";
import { FoodCopies, FoodData, type Replaced } from "../food/data/FoodData";
import { SharesPanel } from "../food/targets/SharesPanel";
import { TastesPanel } from "../food/targets/TastesPanel";
import { useFoodState } from "../food/useFoodState";
import { Parts } from "./Parts";

export function FoodSettingsPanel() {
  const { data, error, reload } = useFoodState();
  /** Restoring or deleting changes everything below, which is read again. */
  const [replaced, setReplaced] = useState<{ times: number; text: string }>({ times: 0, text: "" });
  const notice = replaced.text && (
    <p className="banner banner-ok" role="status">
      {replaced.text}
    </p>
  );
  const onReplaced = (what: Replaced) => {
    setReplaced((r) => ({ times: r.times + 1, text: what === "restored" ? "Copia restaurada. Lo que tenías antes está en las copias de la app." : "Los datos de Comida se han borrado." }));
    reload();
  };
  if (error)
    return (
      <p className="banner banner-error" role="alert">
        {error}
      </p>
    );
  if (!data) return <p className="loading">Cargando…</p>;
  if (data.status !== "ready")
    return (
      <div className="settings-body">
        {notice}
        <p>{data.message ?? "Comida todavía no está configurada. Ábrela desde Recetas."}</p>
        {/* A copy can also be brought back after deleting everything, or on a new computer. */}
        {data.status === "needs_setup" && <FoodCopies key={replaced.times} onReplaced={onReplaced} />}
      </div>
    );
  return (
    <div className="settings-body">
      <h2>Comida</h2>
      {notice}
      <Parts
        label="Apartados de Comida"
        version={replaced.times}
        parts={[
          { id: "basics", label: "Lo básico", body: <FoodSettingsForm state={data} /> },
          { id: "tastes", label: "Gustos", body: <TastesPanel /> },
          { id: "shares", label: "Reparto", body: <SharesPanel /> },
          { id: "data", label: "Datos", body: <FoodData onReplaced={onReplaced} /> },
        ]}
      />
    </div>
  );
}

function FoodSettingsForm({ state }: { state: FoodState }) {
  if (!state.settings) return <p>No se han podido leer los ajustes de Comida.</p>;
  return <Answers state={state} settings={state.settings} />;
}

/** The stored amount while it is not touched: what is typed has no decimals. */
const kept = (text: string | null, stored: number | null | undefined, now: number | null) => (stored != null && text === typed(stored) ? stored : now);

function Answers({ state, settings }: { state: FoodState; settings: FoodSettings }) {
  const stored = state.target;
  const [form, setForm] = useState<SetupForm>(() => setupFrom(settings, stored));
  const [banner, setBanner] = useState<{ kind: "ok" | "error"; text: string }>();
  const [saving, setSaving] = useState(false);
  const target = useTarget(form);
  // The hours of the current meals keep their names; another number of meals starts from the usual ones.
  const schedules = state.schedules.map((s) => (s.length === settings.meals.length ? settings.meals : s));
  const change = (patch: Partial<SetupForm>) => {
    setForm({ ...form, ...patch });
    setBanner(undefined);
  };
  const save = async () => {
    const input = target.energy === null ? null : setupInput(form, kept(form.kcal, stored?.energy_kcal, target.energy), kept(form.protein, stored?.protein_g, target.protein));
    if (!input) return setBanner({ kind: "error", text: "Revisa tu objetivo diario." });
    setSaving(true);
    try {
      await api.completeFoodSetup(input);
      setBanner({ kind: "ok", text: "Cambios guardados." });
    } catch (e) {
      setBanner({ kind: "error", text: errorMessage(e) });
    }
    setSaving(false);
  };
  return (
    <form
      className="settings-answers"
      aria-label="Comida"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="stack">
        <GoalFields form={form} onChange={change} />
        <TargetFields form={form} target={target} onChange={change} />
        <EatingFields form={form} onChange={change} />
        <CookingFields form={form} onChange={change} schedules={schedules} />
      </div>
      <footer className="settings-actions">
        {banner && (
          <p className={`banner banner-${banner.kind}`} role={banner.kind === "error" ? "alert" : "status"}>
            {banner.text}
          </p>
        )}
        <button type="submit" className="btn btn-primary" disabled={saving}>
          {saving ? "Guardando…" : "Guardar cambios"}
        </button>
      </footer>
    </form>
  );
}
