import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { MediaCredit } from "../../ipc/bindings/MediaCredit";

type SourceGroup = {
  key: string;
  credit: MediaCredit;
  basedOn: Set<string>;
  exercises: string[];
};

/** Groups the catalog images by source, creator and licence (read from Rust). */
export function groupCredits(exercises: Exercise[]): SourceGroup[] {
  const groups = new Map<string, SourceGroup>();
  for (const e of exercises) {
    for (const m of e.media ?? []) {
      const c = m.credit;
      const key = `${c.source_name}|${c.creator}|${c.license}`;
      const g = groups.get(key) ?? { key, credit: c, basedOn: new Set<string>(), exercises: [] };
      if (c.based_on) g.basedOn.add(c.based_on.split(" (")[0] ?? c.based_on);
      if (!g.exercises.includes(e.name.es)) g.exercises.push(e.name.es);
      groups.set(key, g);
    }
  }
  return [...groups.values()].sort((a, b) => b.exercises.length - a.exercises.length);
}

/** Attribution of every third-party illustration bundled with the app. */
export function ImageCreditsPanel() {
  const [groups, setGroups] = useState<SourceGroup[]>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.getExerciseLibrary().then(
      (lib) => setGroups(groupCredits(lib.exercises.filter((e) => e.origin !== "custom"))),
      (e) => setError(errorMessage(e)),
    );
  }, []);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!groups) return <p className="loading">Cargando…</p>;
  return (
    <section className="settings-body credits" aria-labelledby="credits-title">
      <h2 id="credits-title">Imágenes de los ejercicios</h2>
      <p className="muted small">
        Las ilustraciones de ejecución son de terceros con licencia abierta. Se han convertido a trazo de un solo
        color, recortado y redimensionado; las versiones adaptadas se distribuyen con la misma licencia. El resto de
        figuras (mapa muscular y pictogramas) son propias de Body OS.
      </p>
      {groups.length === 0 && <p className="muted">No hay imágenes de terceros.</p>}
      {groups.map((g) => (
        <article key={g.key} className="credit-source">
          <h3>{g.credit.source_name}</h3>
          <dl className="facts">
            <div>
              <dt>Autoría</dt>
              <dd>{g.credit.creator}</dd>
            </div>
            <div>
              <dt>Licencia</dt>
              <dd>
                {g.credit.license} <span className="muted small">({g.credit.license_url})</span>
              </dd>
            </div>
            {g.basedOn.size > 0 && (
              <div>
                <dt>Basada en</dt>
                <dd>Parte de las imágenes: {[...g.basedOn].join(", ")}</dd>
              </div>
            )}
            <div>
              <dt>Cambios</dt>
              <dd>{g.credit.changes}</dd>
            </div>
            <div>
              <dt>Origen</dt>
              <dd className="small">{g.credit.source_url.split("/blob/")[0]}</dd>
            </div>
          </dl>
          <details>
            <summary>
              {g.exercises.length} {g.exercises.length === 1 ? "ejercicio" : "ejercicios"}
            </summary>
            <p className="small">{g.exercises.sort((a, b) => a.localeCompare(b, "es")).join(", ")}</p>
          </details>
        </article>
      ))}
    </section>
  );
}
