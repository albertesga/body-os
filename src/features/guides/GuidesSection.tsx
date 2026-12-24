import { useEffect, useRef, useState } from "react";
import { api } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { useLoad } from "../../shared/useLoad";
import { zoneOf } from "../../shared/zones";
import { GuideLayer } from "./GuideLayer";

/** What to do for each purpose: one picture per guide, everything else inside it. */
export function GuidesSection(props: {
  byId: ReadonlyMap<string, Exercise>;
  /** Grows when the routines change elsewhere in the screen. */
  refreshKey?: number;
  onOpenExercise: (id: string) => void;
  /** A routine of a guide is now one of the user's: `refreshKey` has to grow. */
  onAdded: () => void;
  onPlaceInWeek: () => void;
}) {
  const guides = useLoad(api.getTrainingGuides);
  const { reload } = guides;
  const [open, setOpen] = useState<string>();
  const seen = useRef(props.refreshKey);
  useEffect(() => {
    if (seen.current !== props.refreshKey) reload();
    seen.current = props.refreshKey;
  }, [props.refreshKey, reload]);

  const guide = guides.data?.guides.find((g) => g.id === open);
  return (
    <section className="guides" aria-labelledby="guides-title">
      <h2 id="guides-title">Recomendaciones para mejorar</h2>
      {guides.error && !guide && (
        <p className="banner banner-error" role="alert">
          {guides.error}
        </p>
      )}
      <div className="guide-cards">
        {guides.data?.guides.map((g) => {
          const art = props.byId.get(g.art);
          return (
            <button key={g.id} type="button" className="guide-card" data-zone={art && zoneOf(art)} onClick={() => setOpen(g.id)}>
              {art && <ExerciseArt exercise={art} decorative />}
              <strong>{g.title}</strong>
              <span>{g.summary}</span>
            </button>
          );
        })}
      </div>
      {guide && guides.data && (
        <GuideLayer
          guide={guide}
          sources={guides.data.sources}
          byId={props.byId}
          error={guides.error}
          onClose={() => setOpen(undefined)}
          onOpenExercise={props.onOpenExercise}
          onAdded={props.onAdded}
          onPlaceInWeek={() => {
            setOpen(undefined);
            props.onPlaceInWeek();
          }}
        />
      )}
    </section>
  );
}
