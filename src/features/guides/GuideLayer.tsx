import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GuideRoutine } from "../../ipc/bindings/GuideRoutine";
import type { GuideSource } from "../../ipc/bindings/GuideSource";
import type { TrainingGuide } from "../../ipc/bindings/TrainingGuide";
import { formatMinutes } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import { Layer } from "../../shared/Layer";
import { zoneOf } from "../../shared/zones";
import { doseText } from "../today/session";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";

/** "Pádel: fuerza" → "Fuerza": the guide already says what it is about. */
const shortName = (name: string) => {
  const own = name.split(": ").at(-1) ?? name;
  return own.charAt(0).toUpperCase() + own.slice(1);
};

/** Sets and repetitions, and how hard: "3 × 3–6 · ≥80 % 1RM", "2 × 8–15 · deja 3 en reserva". */
const howMuch = (i: RoutineItem) => [doseText(i), i.load_intent?.includes("%") ? i.load_intent : i.rir_target && `deja ${i.rir_target} en reserva`].filter(Boolean).join(" · ");

/** One guide: when to stop, what matters most and its routines, ready to be added. */
export function GuideLayer(props: {
  guide: TrainingGuide;
  sources: GuideSource[];
  byId: ReadonlyMap<string, Exercise>;
  /** The guides could not be read again after adding a routine. */
  error?: string;
  onClose: () => void;
  onOpenExercise: (id: string) => void;
  onAdded: () => void;
  onPlaceInWeek: () => void;
}) {
  const { guide, byId } = props;
  const [shown, setShown] = useState(guide.routines[0]?.id);
  const art = byId.get(guide.art);
  const routine = guide.routines.find((r) => r.id === shown);
  const label = (id: string) => props.sources.find((s) => s.id === id)?.label ?? id;
  const cited = props.sources.filter((s) => guide.ideas.some((i) => i.sources.includes(s.id)));

  return (
    <Layer label={guide.title} closeLabel="Cerrar guía" onClose={props.onClose} className="guide">
      <header className="guide-head" data-zone={art && zoneOf(art)}>
        <div>
          <h2 className="display">{guide.title}</h2>
          <p>{guide.summary}</p>
        </div>
        {art && <ExerciseArt exercise={art} moving decorative />}
      </header>
      <div className="guide-body">
        {props.error && (
          <p className="banner banner-error" role="alert">
            {props.error}
          </p>
        )}
        <section aria-labelledby="guide-ideas">
          <h3 id="guide-ideas">Lo que más cuenta</h3>
          <ol className="guide-ideas">
            {guide.ideas.map((i) => (
              <li key={i.title}>
                <strong>{i.title}</strong>
                <p>{i.text}</p>
                {i.sources.length ? (
                  i.sources.map((s) => (
                    <span key={s} className="tag">
                      {label(s)}
                    </span>
                  ))
                ) : (
                  <span className="tag">Criterio práctico</span>
                )}
              </li>
            ))}
          </ol>
        </section>
        <div className="banner banner-warn" role="note" aria-label="Antes de empezar">
          {guide.warnings.map((w) => (
            <p key={w}>{w}</p>
          ))}
        </div>
        <section aria-labelledby="guide-routines">
          <h3 id="guide-routines">Rutinas listas para ti</h3>
          <div className="segmented" role="group" aria-label="Rutina">
            {guide.routines.map((r) => (
              <button key={r.id} type="button" aria-pressed={r.id === shown} onClick={() => setShown(r.id)}>
                {shortName(r.name)}
              </button>
            ))}
          </div>
          {routine && <RoutineOfGuide key={routine.id} guideId={guide.id} routine={routine} byId={byId} onOpenExercise={props.onOpenExercise} onAdded={props.onAdded} onPlaceInWeek={props.onPlaceInWeek} />}
        </section>
        <Fold summary="De dónde sale">
          <ul className="guide-sources">
            {cited.map((s) => (
              <li key={s.id}>
                <strong>{s.label}</strong>. {s.citation}. doi:{s.doi}
                <p className="muted">{s.limits}</p>
              </li>
            ))}
          </ul>
          <p className="muted">Los ejercicios, su orden, para qué sirven, los días y las dosis de cada rutina son criterio práctico: puedes cambiarlos.</p>
        </Fold>
      </div>
    </Layer>
  );
}

function RoutineOfGuide(props: { guideId: string; routine: GuideRoutine; byId: ReadonlyMap<string, Exercise>; onOpenExercise: (id: string) => void; onAdded: () => void; onPlaceInWeek: () => void }) {
  const { routine: r, byId } = props;
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();
  const add = async () => {
    if (saving) return;
    setSaving(true);
    try {
      await api.addGuideRoutine(props.guideId, r.id);
      setError(undefined);
      props.onAdded();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };
  return (
    <article className="guide-routine" aria-label={r.name}>
      <header>
        <div>
          <p className="guide-when">{r.when}</p>
          <p>
            {r.summary} Unos {formatMinutes(r.duration_s)}.
          </p>
        </div>
        {/* The same button changes its job and is never disabled: it would lose the focus. */}
        <div className="guide-add">
          <span role="status">{r.added ? "Ya está en tus rutinas" : ""}</span>
          <button type="button" className={r.added ? "btn" : "btn btn-primary"} aria-disabled={saving} onClick={r.added ? props.onPlaceInWeek : () => void add()}>
            {r.added ? "Ponerla en mi semana" : "Añadir a mis rutinas"}
          </button>
        </div>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <ol className="guide-items" aria-label={`Ejercicios de ${r.name}`}>
        {r.items.map(({ item, why }) => {
          const e = byId.get(item.exercise_id);
          return (
            <li key={item.exercise_id}>
              <button type="button" className="guide-item" onClick={() => props.onOpenExercise(item.exercise_id)}>
                <span className="thumb" data-zone={e && zoneOf(e)}>
                  <ExerciseArt exercise={e ?? { name: { es: "?", en: "?" }, media: [] }} decorative />
                </span>
                <span>
                  <strong>{e?.name.es ?? "Ejercicio no disponible"}</strong>
                  <span>{why}</span>
                  <span className="muted">{howMuch(item)}</span>
                </span>
              </button>
            </li>
          );
        })}
      </ol>
      <p className="muted">Toca un ejercicio para ver cómo se hace.</p>
      {r.light && <p>Sin pesas no hay carga suficiente para la fuerza máxima: con tu material, esta rutina trabaja la fuerza general.</p>}
      {r.missing.length > 0 && <p>Falta {r.missing.map((id) => byId.get(id)?.name.es ?? id).join(", ")}: no encaja con tu material o tu nivel. Puedes añadir otro ejercicio al editar la rutina.</p>}
    </article>
  );
}
