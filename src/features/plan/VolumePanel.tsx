import { useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Inclusion } from "../../ipc/bindings/Inclusion";
import type { WeeklyVolume } from "../../ipc/bindings/WeeklyVolume";
import { addDays, dayLabel, weekStart } from "../../shared/dates";
import { MiniBody } from "../exercises/ExerciseFigure";
import { muscleLabel } from "../exercises/labels";
import { GROUP_LABELS, INCLUSION_LABELS, WEIGHTED_NOTE } from "./labels";

const fmt = (n: number) => n.toLocaleString("es-ES", { maximumFractionDigits: 1 });

/** Planned weekly volume: direct and indirect sets always shown apart. */
export function VolumePanel(props: { catalog: AnatomyCatalog; today: string; refreshKey: number }) {
  const [week, setWeek] = useState(weekStart(props.today));
  const [volume, setVolume] = useState<WeeklyVolume>();
  const [error, setError] = useState<string>();
  const [factor, setFactor] = useState<string>("");

  useEffect(() => {
    let alive = true;
    api.getWeeklyVolume(week).then(
      (v) => {
        if (!alive) return;
        setVolume(v);
        setFactor(String(v.indirect_factor));
      },
      (e) => alive && setError(errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  }, [week, props.refreshKey]);

  const saveFactor = async () => {
    try {
      const f = await api.savePlanSettings(Number(factor));
      setVolume(await api.getWeeklyVolume(week));
      setFactor(String(f));
      setError(undefined);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const byInclusion = useMemo(() => {
    const out: Record<Inclusion, string[]> = { direct: [], "indirect-only": [], "not-included": [] };
    for (const m of volume?.muscles ?? []) out[m.inclusion].push(m.muscle_id);
    return out;
  }, [volume]);
  const direct = useMemo(() => new Set(byInclusion.direct), [byInclusion]);
  const indirect = useMemo(() => new Set(byInclusion["indirect-only"]), [byInclusion]);

  return (
    <section className="volume" aria-labelledby="volume-title">
      <div className="panel-head">
        <h2 id="volume-title">Volumen semanal planificado</h2>
        <div className="week-nav">
          <button type="button" className="icon-btn" aria-label="Semana anterior" onClick={() => setWeek(addDays(week, -7))}>
            ‹
          </button>
          <span>Semana del {dayLabel(week)}</span>
          <button type="button" className="icon-btn" aria-label="Semana siguiente" onClick={() => setWeek(addDays(week, 7))}>
            ›
          </button>
        </div>
      </div>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {volume && (
        <>
          <p className="muted small">
            {volume.basis === "scheduled"
              ? "Series de las sesiones de fuerza programadas o completadas esa semana."
              : "Esa semana no tiene sesiones: se cuenta cada rutina activa del patrón semanal una vez."}{" "}
            Es volumen planificado, no realizado.
          </p>
          <div className="form-row factor-row">
            <label className="field">
              <span>Factor de series indirectas (0–1)</span>
              <input type="number" min={0} max={1} step={0.05} value={factor} onChange={(e) => setFactor(e.target.value)} />
            </label>
            <button type="button" className="btn" onClick={saveFactor}>
              Aplicar factor
            </button>
          </div>
          <p className="muted small">{WEIGHTED_NOTE}</p>
          <table className="volume-table">
            <caption className="sr-only">Series por grupo muscular</caption>
            <thead>
              <tr>
                <th scope="col">Grupo</th>
                <th scope="col">Directas</th>
                <th scope="col">Indirectas</th>
                <th scope="col">Estimación ponderada</th>
                <th scope="col">Referencia</th>
              </tr>
            </thead>
            <tbody>
              {volume.groups.map((g) => (
                <tr key={g.group_id}>
                  <th scope="row">{GROUP_LABELS[g.group_id] ?? g.group_id}</th>
                  <td>{g.count.direct}</td>
                  <td>{g.count.indirect}</td>
                  <td>{fmt(g.count.weighted)}</td>
                  <td className="muted">{g.reference_sets ? `≥${g.reference_sets}/sem (ACSM 2026)` : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {volume.groups.some((g) => g.reference_sets) && (
            <p className="muted small">
              10 o más series semanales por grupo se asocian a más hipertrofia (dosis-respuesta, ACSM 2026). Es una referencia, no una obligación: no hace falta el mismo volumen en todos los músculos.
            </p>
          )}
          <div className="volume-map">
            <div className="mini-bodies" aria-label="Músculos incluidos en el mapa">
              <MiniBody view="anterior" catalog={props.catalog} primary={direct} secondary={indirect} />
              <MiniBody view="posterior" catalog={props.catalog} primary={direct} secondary={indirect} />
              <p className="legend small">
                <span className="swatch swatch-primary" /> Directas <span className="swatch swatch-secondary" /> Solo indirectas <span className="swatch swatch-none" /> No incluidos
              </p>
            </div>
            <div className="inclusion-lists">
              {(Object.keys(INCLUSION_LABELS) as Inclusion[]).map((k) => (
                <section key={k} aria-label={INCLUSION_LABELS[k]}>
                  <h3>
                    {INCLUSION_LABELS[k]} ({byInclusion[k].length})
                  </h3>
                  <ul className="chips">
                    {byInclusion[k].map((m) => {
                      const c = volume.muscles.find((x) => x.muscle_id === m)!.count;
                      return (
                        <li key={m} className="chip">
                          {muscleLabel(m)}
                          {k !== "not-included" && <span className="muted"> · {c.direct} dir. · {c.indirect} ind.</span>}
                        </li>
                      );
                    })}
                  </ul>
                </section>
              ))}
            </div>
          </div>
        </>
      )}
    </section>
  );
}
