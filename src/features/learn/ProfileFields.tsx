// What the user studies, when and how much: the same questions in the setup and in Settings.
import { useId, type ReactNode } from "react";
import type { LearnDomain } from "../../ipc/bindings/LearnDomain";
import type { StudySettings } from "../../ipc/bindings/learn/StudySettings";
import { DAILY_MINUTES, domainLook, LEVELS, SESSION_MAX, TIME_SLOTS, WEEKDAYS } from "./labels";

export type ProfileErrors = { domains?: string; level?: string; days?: string };

/** What is missing before the answers can be saved. */
export function profileErrors(s: StudySettings): ProfileErrors | null {
  const e: ProfileErrors = {
    domains: s.domains.length === 0 ? "Elige al menos un tema." : undefined,
    level: s.domains.includes("english") && !s.englishLevel ? "Elige tu nivel aproximado." : undefined,
    days: s.studyDays.length === 0 ? "Elige al menos un día." : undefined,
  };
  return e.domains || e.level || e.days ? e : null;
}

function Ask(props: { title: string; error?: string; hint?: string; children: ReactNode }) {
  const id = useId();
  return (
    <fieldset className="q" aria-describedby={props.error || props.hint ? id : undefined}>
      <legend>{props.title}</legend>
      {props.children}
      {props.error ? (
        <p id={id} className="field-error" role="alert">
          {props.error}
        </p>
      ) : (
        props.hint && (
          <p id={id} className="muted">
            {props.hint}
          </p>
        )
      )}
    </fieldset>
  );
}

const withOwn = (list: number[], own: number) => (list.includes(own) ? list : [...list, own].sort((a, b) => a - b));

/** `more` adds what the setup leaves for Settings. */
export function ProfileFields(props: { domains: LearnDomain[]; value: StudySettings; errors?: ProfileErrors | null; more?: boolean; onChange: (next: StudySettings) => void }) {
  const { value: v, errors, onChange } = props;
  const toggleDomain = (id: string) => onChange({ ...v, domains: v.domains.includes(id) ? v.domains.filter((d) => d !== id) : [...v.domains, id] });
  const toggleDay = (day: number) => onChange({ ...v, studyDays: v.studyDays.includes(day) ? v.studyDays.filter((d) => d !== day) : [...v.studyDays, day].sort((a, b) => a - b) });
  return (
    <>
      <Ask title="Elige en orden de preferencia" error={errors?.domains} hint={v.domains.length > 1 ? "Para cambiar el orden, quita uno y vuelve a elegirlo: pasa al final." : undefined}>
        <div className="doms">
          {props.domains.map((d) => {
            const at = v.domains.indexOf(d.id);
            return (
              <button key={d.id} type="button" data-domain={domainLook(d.id)} aria-pressed={at >= 0} aria-label={at >= 0 ? `${d.name}, preferencia ${at + 1}` : d.name} onClick={() => toggleDomain(d.id)}>
                <em>{at >= 0 ? at + 1 : ""}</em>
                {d.name}
              </button>
            );
          })}
        </div>
      </Ask>
      {v.domains.includes("english") && (
        <Ask title="¿Cuál es tu nivel de inglés?" error={errors?.level} hint="Solo decide por dónde empieza el camino. Podrás abrir cualquier tema.">
          <div className="picks-row">
            {LEVELS.map((l) => (
              <button key={l} type="button" aria-pressed={v.englishLevel === l} onClick={() => onChange({ ...v, englishLevel: l })}>
                {l}
              </button>
            ))}
          </div>
        </Ask>
      )}
      <Ask title="¿Cuánto tiempo al día?">
        <div className="picks-row">
          {withOwn(DAILY_MINUTES, v.dailyMinutes).map((m) => (
            <button key={m} type="button" aria-pressed={v.dailyMinutes === m} onClick={() => onChange({ ...v, dailyMinutes: m })}>
              {m} min
            </button>
          ))}
        </div>
      </Ask>
      <Ask title="¿Qué días?" error={errors?.days}>
        <div className="picks-row">
          {WEEKDAYS.map((d, i) => (
            <button key={d.label} type="button" aria-label={d.label} aria-pressed={v.studyDays.includes(i)} onClick={() => toggleDay(i)}>
              {d.short}
            </button>
          ))}
        </div>
      </Ask>
      {props.more && (
        <>
          <Ask title="¿Cuándo prefieres estudiar?" hint="Al proponer la semana se busca hueco ahí primero.">
            <div className="picks-row">
              {TIME_SLOTS.map((t) => (
                <button key={t.label} type="button" aria-pressed={v.timeSlot === t.id} onClick={() => onChange({ ...v, timeSlot: t.id })}>
                  {t.label}
                </button>
              ))}
            </div>
          </Ask>
          <Ask title="¿Cuánto puede durar una sesión, como mucho?">
            <div className="picks-row">
              {withOwn(SESSION_MAX, v.sessionMax).map((m) => (
                <button key={m} type="button" aria-label={`${m} min como mucho`} aria-pressed={v.sessionMax === m} onClick={() => onChange({ ...v, sessionMax: m })}>
                  {m} min
                </button>
              ))}
            </div>
          </Ask>
        </>
      )}
    </>
  );
}
