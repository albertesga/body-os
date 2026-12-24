import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import type { PeriodKind } from "../../ipc/bindings/PeriodKind";
import { BodyMapScreen } from "../body-map/BodyMapScreen";
import { useExerciseLibrary } from "../exercises/useExerciseLibrary";
import { DimensionPanel } from "./DimensionPanel";
import { PERIODS, periodText } from "./labels";
import { MusclePerformanceSection } from "./MusclePerformanceSection";
import { SummaryPanel } from "./SummaryPanel";

/**
 * "Mi cuerpo" inside Progress: the body map with the performance layer, the descriptive summary and
 * the five dimensions. Everything comes from stored data through `get_dashboard`;
 * there is no global score anywhere.
 */
export function DashboardScreen(props: {
  today: string;
  initialHighlightId?: string | null;
  onOpenLibrary?: (muscleId: string) => void;
  onCreateMetric?: () => void;
}) {
  const [period, setPeriod] = useState<PeriodKind>("three-months");
  const [compare, setCompare] = useState(false);
  const [data, setData] = useState<DashboardView>();
  const [error, setError] = useState<string>();
  const [expanded, setExpanded] = useState<string | null>(null);
  const [version, setVersion] = useState(0);
  const lib = useExerciseLibrary();

  useEffect(() => {
    let live = true;
    api.getDashboard(period, compare, props.today).then(
      (d) => {
        if (!live) return;
        setData(d);
        setError(undefined);
      },
      (e) => live && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [period, compare, props.today, version]);

  const reload = useCallback(() => setVersion((v) => v + 1), []);
  const performance = useMemo(() => new Map((data?.regions ?? []).map((r) => [r.region_id, r] as const)), [data]);

  const cardsByKey = useMemo(
    () => new Map((data?.dimensions ?? []).flatMap((d) => d.subdimensions.flatMap((sd) => sd.cards.map((c) => [c.key, c] as const)))),
    [data],
  );
  function openCard(key: string) {
    setExpanded(key);
    // Wait for the dimension to render the expanded card.
    requestAnimationFrame(() => document.getElementById(`card-${key}`)?.scrollIntoView?.({ behavior: "smooth", block: "center" }));
  }

  return (
    <div className="dashboard">
      <h1>Mi cuerpo</h1>
      <div className="dashboard-filters" role="toolbar" aria-label="Periodo">
        <div className="segmented" role="radiogroup" aria-label="Periodo">
          {PERIODS.map((p) => (
            <button key={p.id} type="button" role="radio" aria-checked={period === p.id} onClick={() => setPeriod(p.id)}>
              {p.label}
            </button>
          ))}
        </div>
        {data && (
          <span className="muted small" aria-live="polite">
            {periodText(data.period.from, data.period.to)}
            {compare && data.previous_period ? ` · anterior: ${periodText(data.previous_period.from, data.previous_period.to)}` : ""}
          </span>
        )}
      </div>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      <div className="dashboard-map">
        <BodyMapScreen
          initialHighlightId={props.initialHighlightId}
          onOpenLibrary={props.onOpenLibrary}
          performance={data ? performance : undefined}
          onSelectionChange={reload}
          renderMetrics={(region) => (
            <MusclePerformanceSection
              key={region.muscle_id}
              muscleId={region.muscle_id}
              status={performance.get(region.id)}
              period={period}
              today={props.today}
              exerciseName={(id) => lib.byId.get(id)}
              version={version}
            />
          )}
        />
      </div>

      {!data && !error && <p className="loading">Cargando datos…</p>}
      {data && (
        <>
          <SummaryPanel summary={data.summary} cards={cardsByKey} onOpen={openCard} />
          <div className="page-head metrics-head">
            <h2>Tus medidas</h2>
            <label className="check">
              <input type="checkbox" checked={compare} disabled={period === "all"} onChange={(e) => setCompare(e.target.checked)} />
              Comparar con el periodo anterior
            </label>
          </div>
          <div className="dimensions">
            {data.dimensions.map((d) => (
              <DimensionPanel
                key={d.id}
                dimension={d}
                expandedKey={expanded}
                onExpand={setExpanded}
                today={props.today}
                onChanged={reload}
                onCreateMetric={() => props.onCreateMetric?.()}
              />
            ))}
          </div>
          <p className="muted small">
            Sin nota global: cada métrica tiene su propia evolución. Los valores estimados se marcan como estimación y las tendencias no
            afirman más de lo que permiten los datos.
          </p>
        </>
      )}
    </div>
  );
}
