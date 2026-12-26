// "Para ganar flexibilidad": which area, what changes in the execution and how much, in sight.
// The marks come from the catalog and the doses from Rust; exercises without a mark show nothing.
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { FlexibilityDose } from "../../ipc/bindings/FlexibilityDose";
import { FLEXIBILITY_ROLE_LABELS, FLEXIBILITY_ZONE_LABELS, formatRange } from "./labels";

const FIELD_LABELS: Record<string, string> = { sets: "Series", reps: "Repeticiones", duration_s: "Duración", days_per_week: "Días", rir: "RIR" };

export function FlexibilityBlock({ exercise: e, doses }: { exercise: Exercise; doses: FlexibilityDose[] }) {
  const mark = e.flexibility;
  const dose = doses.find((d) => d.role === mark?.role);
  if (!mark || !dose) return null;
  // Exercises recorded without RIR (loaded mobility) do not ask for it here either.
  const rir = e.tracking.includes("rir") ? dose.rir : null;
  const amount = dose.reps ? formatRange(dose.reps) : dose.duration_s ? formatRange(dose.duration_s, " s") : "";
  const how = [
    `${formatRange(dose.sets)} × ${amount}${e.tracking.includes("side") ? " por lado" : ""}`,
    `${formatRange(dose.days_per_week)} días por semana`,
    ...(rir ? [`deja ${formatRange(rir)} en reserva`] : []),
  ];
  return (
    <section aria-labelledby="sheet-flex" className="flex-block">
      <h3 id="sheet-flex">Para ganar flexibilidad</h3>
      <ul className="pills" aria-label="Zonas y tipo">
        {mark.zones.map((z) => (
          <li key={z}>{FLEXIBILITY_ZONE_LABELS[z]}</li>
        ))}
        <li>{FLEXIBILITY_ROLE_LABELS[mark.role]}</li>
      </ul>
      <p>{mark.how}</p>
      <p>
        <strong>{how.join(" · ")}</strong>
      </p>
      {dose.notes.map((n) => (
        <p key={n} className="muted small">
          {n}
        </p>
      ))}
      <details className="sources">
        <summary>De dónde sale esta dosis</summary>
        <ul>
          {dose.bases
            .filter((b) => b.field !== "rir" || rir)
            .map((b) => (
              <li key={b.field}>
                {FIELD_LABELS[b.field] ?? b.field}: {b.text}
                {!b.verified && !b.text.includes("sin referencia verificada") && " (sin referencia verificada)"}
              </li>
            ))}
        </ul>
      </details>
    </section>
  );
}
