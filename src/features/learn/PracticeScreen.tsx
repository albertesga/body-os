// Practicar: the reviews of the day and the gallery of exercises.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { FormatStatus } from "../../ipc/bindings/learn/FormatStatus";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { ReviewQueue } from "../../ipc/bindings/learn/ReviewQueue";
import { useLoad } from "../../shared/useLoad";
import { FORMATS, FormatDrawing } from "./formats";
import { countOf, domainLook } from "./labels";
import type { LearnLayer } from "./LearnLayers";
import { JotButton } from "./notes/JotButton";
import type { StudyTarget } from "./session/SessionLayer";
import { useCanSpeak } from "./session/speech";
import { useRefresh } from "./useRefresh";
import { PendingPractice } from "./focus/PendingPractice";
import { PendingVideos } from "./video/PendingVideos";

const MORE = [
  { kind: "methods", name: "Todos los métodos", about: "Para qué sirve cada uno y qué estudios lo respaldan" },
  { kind: "plans", name: "Prácticas que se repiten", about: "Hablar, argumentar o contar historias varias veces por semana" },
  { kind: "works", name: "Lo que has hecho", about: "Tus textos y discursos, con su fecha" },
  { kind: "sessions", name: "Sesiones anteriores", about: "Cuánto duraron y qué quedó" },
] as const;

export function PracticeScreen(props: { state: LearnState; refresh: number; onStudy: (t: StudyTarget) => void; onOpenTopic: (domainId: string, moduleKey: string) => void; onOpen: (l: LearnLayer) => void }) {
  const formats = useLoad(api.listFormats);
  const path = useLoad(api.getLearnPath);
  useRefresh(props.refresh, formats.reload);
  useRefresh(props.refresh, path.reload);
  const canSpeak = useCanSpeak();
  const [domain, setDomain] = useState("");
  const chosen = props.state.settings?.domains ?? [];
  const domains = chosen.map((id) => props.state.domains.find((d) => d.id === id)).filter((d) => !!d);
  const nextOf = (id: string) => path.data?.domains.find((d) => d.domainId === id)?.next;
  const nameOf = (id: string) => domains.find((d) => d.id === id)?.name ?? "";
  const visible = (formats.data ?? []).filter((f) => FORMATS[f.key] && (!domain || f.domainId === domain) && (canSpeak || !f.audio));
  const mute = !canSpeak && (formats.data ?? []).some((f) => f.audio && (!domain || f.domainId === domain));
  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1>Practicar</h1>
        <div className="row">
          <button type="button" className="btn" onClick={() => props.onOpen({ kind: "focus" })}>
            Sesión a medida
          </button>
          <JotButton />
        </div>
      </header>
      <Reviews refresh={props.refresh} onStudy={props.onStudy} />
      <PendingPractice refresh={props.refresh} onOpen={props.onOpen} />
      <PendingVideos refresh={props.refresh} onRecall={(f) => props.onOpen({ kind: "follow-up", id: f.id })} onWatch={(sourceId) => props.onOpen({ kind: "video", sourceId })} />
      {domains.length > 1 && (
        <div className="find">
          <div className="picks-row" role="group" aria-label="De qué">
            <button type="button" aria-pressed={!domain} onClick={() => setDomain("")}>
              Todos
            </button>
            {domains.map((d) => (
              <button key={d.id} type="button" aria-pressed={domain === d.id} onClick={() => setDomain(d.id)}>
                {d.name}
              </button>
            ))}
          </div>
        </div>
      )}
      {formats.error && (
        <p className="banner banner-error" role="alert">
          {formats.error}
        </p>
      )}
      <ul className="formats">
        {visible.map((f) => (
          <Format key={`${f.domainId}-${f.key}`} f={f} domainName={domains.length > 1 && !domain ? nameOf(f.domainId) : ""} next={nextOf(f.domainId)} onStudy={props.onStudy} onOpenTopic={props.onOpenTopic} />
        ))}
      </ul>
      {mute && (
        <p className="muted">
          «Escucha y elige» y «Dictado» necesitan una voz inglesa instalada en el equipo, para no enviar nada por internet. En el Mac se añade en Ajustes del Sistema, Accesibilidad, Contenido leído, Voz del sistema.
        </p>
      )}
      <section className="more-ways" aria-label="Más">
        <ul className="rows">
          {MORE.map((m) => (
            <li key={m.kind}>
              <button type="button" onClick={() => props.onOpen({ kind: m.kind })}>
                <b>{m.name}</b>
                <span>{m.about}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}

function Format(props: { f: FormatStatus; domainName: string; next: { key: string; title: string } | null | undefined; onStudy: (t: StudyTarget) => void; onOpenTopic: (domainId: string, moduleKey: string) => void }) {
  const { f, next } = props;
  const look = FORMATS[f.key]!;
  const text = (
    <>
      <b>{look.name}</b>
      <span>{look.about}</span>
      {props.domainName && <span>{props.domainName}</span>}
    </>
  );
  if (f.available)
    return (
      <li data-domain={domainLook(f.domainId)}>
        <button type="button" onClick={() => props.onStudy({ kind: "round", domainId: f.domainId, format: f.key })}>
          <FormatDrawing format={f.key} />
          {text}
        </button>
      </li>
    );
  return (
    <li data-domain={domainLook(f.domainId)} data-off="">
      <FormatDrawing format={f.key} />
      <div>
        {text}
        {f.missing && <span>{f.missing}.</span>}
        {next && (
          <button type="button" className="btn" onClick={() => props.onOpenTopic(f.domainId, next.key)}>
            Ver «{next.title}»
          </button>
        )}
      </div>
    </li>
  );
}

function dueText(q: ReviewQueue): string {
  const later = q.dueTotal - q.items.length;
  return ["Primero, lo que más cerca está de olvidarse.", later > 0 && `${countOf(later, "pregunta queda", "preguntas quedan")} para otro día: hoy ya hay bastante.`].filter(Boolean).join(" ");
}

const dueReviews = () => api.getReviewQueue();

function Reviews({ refresh, onStudy }: { refresh: number; onStudy: (t: StudyTarget) => void }) {
  const queue = useLoad(dueReviews);
  useRefresh(refresh, queue.reload);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [moved, setMoved] = useState(false);
  const q = queue.data;
  const postpone = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await api.postponeReviews({ scope: "today", id: null, domainId: null, days: 1, until: null });
      setMoved(true);
      queue.reload();
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  if (queue.error)
    return (
      <p className="banner banner-error" role="alert">
        {queue.error}
      </p>
    );
  if (!q) return null;
  const n = q.items.length;
  return (
    <>
      <section className="due" aria-label="Repasos de hoy">
        <span className="big">{n}</span>
        <p role="status">
          <b>{n > 0 ? (n === 1 ? "repaso para hoy" : "repasos para hoy") : moved ? "Pasan a los próximos días" : "Nada que repasar hoy"}</b>
          {n > 0 ? dueText(q) : moved ? "No cuentan como retraso." : "Lo que estudies hoy volverá en unos días."}
        </p>
        {n > 0 && (
          <div className="row">
            <button type="button" className="btn btn-on btn-xl" disabled={busy} onClick={() => onStudy({ kind: "review" })}>
              Repasar
            </button>
            <button type="button" className="btn btn-outline" disabled={busy} onClick={() => void postpone()}>
              Dejarlo para mañana
            </button>
          </div>
        )}
      </section>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
