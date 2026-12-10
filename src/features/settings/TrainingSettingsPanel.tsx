import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { EquipmentKind } from "../../ipc/bindings/EquipmentKind";
import type { TrainingSettings } from "../../ipc/bindings/TrainingSettings";
import { formatNumber, KG_PER_LB, parseNumber } from "../../shared/units";
import { EQUIPMENT_KIND_LABELS } from "../exercises/labels";

const LOADED: EquipmentKind[] = ["barbell", "smith", "dumbbell", "machine", "cable", "kettlebell"];

/** Weight unit and minimum load increments (heuristic defaults, editable). */
export function TrainingSettingsPanel() {
  const [settings, setSettings] = useState<TrainingSettings>();
  const [values, setValues] = useState<Record<string, string>>({});
  const [banner, setBanner] = useState<{ kind: "ok" | "error"; text: string }>();

  const show = (s: TrainingSettings) => {
    setSettings(s);
    const u = s.weight_unit;
    setValues(
      Object.fromEntries(
        LOADED.map((k) => {
          const kg = s.equipment_increments.find((e) => e.equipment === k)?.increment_kg;
          return [k, kg === undefined ? "" : formatNumber(u === "kg" ? kg : Math.round((kg / KG_PER_LB) * 100) / 100)];
        }),
      ),
    );
  };

  useEffect(() => {
    api.getTrainingSettings().then(show, (e) => setBanner({ kind: "error", text: errorMessage(e) }));
  }, []);

  if (!settings) return null;
  const unit = settings.weight_unit;

  const save = async (next: Partial<TrainingSettings>) => {
    const target = next.weight_unit ?? unit;
    const equipment = [];
    for (const k of LOADED) {
      const n = parseNumber(values[k] ?? "");
      if (n === undefined) return setBanner({ kind: "error", text: `Incremento no válido en ${EQUIPMENT_KIND_LABELS[k]}.` });
      if (n !== null) equipment.push({ equipment: k, increment_kg: Math.round((unit === "kg" ? n : n * KG_PER_LB) * 1000) / 1000 });
    }
    try {
      show(await api.saveTrainingSettings({ ...settings, weight_unit: target, equipment_increments: equipment }));
      setBanner({ kind: "ok", text: "Ajustes de entrenamiento guardados." });
    } catch (e) {
      setBanner({ kind: "error", text: errorMessage(e) });
    }
  };

  return (
    <section className="sheet training-settings" aria-label="Ajustes de entrenamiento">
      <h2>Entrenamiento</h2>
      <div className="segmented" role="group" aria-label="Unidad de peso">
        <button type="button" aria-pressed={unit === "kg"} onClick={() => unit !== "kg" && void save({ weight_unit: "kg" })}>
          Kilogramos (kg)
        </button>
        <button type="button" aria-pressed={unit === "lb"} onClick={() => unit !== "lb" && void save({ weight_unit: "lb" })}>
          Libras (lb)
        </button>
      </div>
      <p className="muted small">Los datos se guardan siempre en kg; cambiar la unidad solo cambia cómo se muestran.</p>
      <h3>Incremento mínimo de carga ({unit})</h3>
      <p className="muted small">Valores por defecto orientativos (práctica profesional, sin referencia verificada). Se usan en los controles rápidos y en las recomendaciones.</p>
      <div className="form-row">
        {LOADED.map((k) => (
          <label key={k} className="field">
            <span>{EQUIPMENT_KIND_LABELS[k]}</span>
            <input inputMode="decimal" value={values[k] ?? ""} onChange={(e) => setValues({ ...values, [k]: e.target.value })} />
          </label>
        ))}
      </div>
      <div className="sheet-actions">
        <button type="button" className="btn btn-primary" onClick={() => void save({})}>
          Guardar incrementos
        </button>
      </div>
      {banner && (
        <p className={`banner banner-${banner.kind}`} role={banner.kind === "error" ? "alert" : "status"}>
          {banner.text}
        </p>
      )}
    </section>
  );
}
