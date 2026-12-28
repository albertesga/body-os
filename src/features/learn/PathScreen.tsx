// Camino: the topics of each domain in order, by blocks, with what is remembered of each one.
import { useState } from "react";
import { EmptyState } from "../../app/EmptyState";
import { api, errorMessage } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import type { DomainPath } from "../../ipc/bindings/learn/DomainPath";
import type { ModuleStatus } from "../../ipc/bindings/learn/ModuleStatus";
import { formatNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { countOf, domainLook, isWorkshop } from "./labels";
import { JotButton } from "./notes/JotButton";
import { Seg } from "./Seg";
import { Sizes } from "./Sizes";
import type { StudyTarget } from "./session/SessionLayer";
import { useRefresh } from "./useRefresh";

/** Remembered whole or, in a workshop, practised. */
const isFull = (m: ModuleStatus) => (m.workshop ? m.workshop.done : isRemembered(m));
const isRemembered = (m: ModuleStatus) => m.imported && m.cardCount > 0 && m.remembered >= m.cardCount;

/** Topics in their order, split every time the block changes. */
function blocks(modules: ModuleStatus[]) {
  const out: { name: string; topics: ModuleStatus[] }[] = [];
  for (const m of modules) {
    const name = m.era ?? (m.level ? `Nivel ${m.level}` : "Temas");
    const last = out.find((b) => b.name === name);
    if (last) last.topics.push(m);
    else out.push({ name, topics: [m] });
  }
  return out;
}

type Props = { state: LearnState; refresh: number; onStudy: (t: StudyTarget) => void; onOpenTopic: (domainId: string, moduleKey: string) => void; onOpenLibrary: () => void };

export function PathScreen(props: Props) {
  const path = useLoad(api.getLearnPath);
  useRefresh(props.refresh, path.reload);
  const [picked, setPicked] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ kind: "ok" | "error"; text: string }>();
  const domains = path.data?.domains ?? [];
  const d = domains.find((x) => x.domainId === picked) ?? domains[0];
  const pending = domains.flatMap((x) => x.modules).filter((m) => !m.imported).length;

  const addAll = async () => {
    setBusy(true);
    setNote(undefined);
    try {
      const { created } = await api.addAllTopics();
      setNote({ kind: "ok", text: `${created === 1 ? "Hemos añadido 1 tarjeta" : `Hemos añadido ${formatNumber(created)} tarjetas`}. Ninguna cuenta como aprendida hasta que la estudies.` });
      path.reload();
    } catch (e) {
      setNote({ kind: "error", text: errorMessage(e) });
    }
    setBusy(false);
  };
  if (!path.data && !path.error) return <p className="loading">Cargando…</p>;
  return (
    <main className="page page-pad" data-domain={d && domainLook(d.domainId)}>
      <header className="page-head">
        <h1>Camino</h1>
        <div className="row">
          <JotButton />
          {pending > 0 && (
            <button type="button" className="btn" disabled={busy} onClick={() => void addAll()}>
              {busy ? "Añadiendo…" : "Añadir todos los temas"}
            </button>
          )}
        </div>
      </header>
      {path.error && (
        <p className="banner banner-error" role="alert">
          {path.error}
        </p>
      )}
      {note && (
        <p className={`banner banner-${note.kind}`} role={note.kind === "error" ? "alert" : "status"}>
          {note.text}
        </p>
      )}
      {domains.length > 1 && (
        <div className="domain-tabs" role="group" aria-label="Qué estudias">
          {domains.map((x) => (
            <button key={x.domainId} type="button" data-domain={domainLook(x.domainId)} aria-pressed={x === d} onClick={() => setPicked(x.domainId)}>
              {x.name}
              <small>{x.modules.length > 0 ? `${x.modules.filter(isFull).length} de ${x.modules.length} ${isWorkshop(x.domainId) ? "sesiones" : "temas"}` : "Tuyo"}</small>
            </button>
          ))}
        </div>
      )}
      {d && <Topics key={d.domainId} domain={d} {...props} />}
    </main>
  );
}

function Topics({ domain: d, ...props }: Props & { domain: DomainPath }) {
  const next = d.modules.find((m) => m.key === d.next?.key);
  const [minutes, setMinutes] = useState(props.state.session_minutes);
  if (d.modules.length === 0)
    return (
      <EmptyState title={`${d.name} es tuyo`} action={{ label: "Ir a la Biblioteca", onClick: props.onOpenLibrary }}>
        No tiene un camino hecho: crea tus tarjetas en la Biblioteca y saldrán en las sesiones.
      </EmptyState>
    );
  const workshop = isWorkshop(d.domainId);
  const started = d.modules.some((m) => (workshop ? isFull(m) : m.remembered > 0));
  return (
    <>
      {next ? (
        <section className="next" aria-label={workshop ? "Siguiente sesión" : "Siguiente tema"}>
          <div>
            <p>
              {started ? "Sigue por aquí" : "Empieza por aquí"}
              {next.level ? `, nivel ${next.level}` : ""}
              {workshop && `, ${next.era}, 1 hora`}
            </p>
            <h2 className="big">{next.title}</h2>
          </div>
          <div className="stack">
            {!workshop && <Sizes value={minutes} onChange={setMinutes} />}
            <div className="row">
              <button
                type="button"
                className="btn btn-on btn-xl"
                onClick={() => props.onStudy(workshop ? { kind: "workshop", domainId: d.domainId, moduleKey: next.key } : { kind: "session", domainId: d.domainId, moduleKey: next.key, minutes })}
              >
                {workshop ? "Ir a la sesión" : "Estudiar"}
              </button>
              <button type="button" className="btn btn-outline" onClick={() => props.onOpenTopic(d.domainId, next.key)}>
                {workshop ? "Ver sus tarjetas" : "Ver el tema"}
              </button>
            </div>
          </div>
        </section>
      ) : (
        <section className="next" aria-label="Camino terminado">
          <div>
            <p>{workshop ? "Has hecho todas las sesiones" : "Has empezado todos los temas"}</p>
            <h2 className="big">Ahora toca que no se olviden</h2>
          </div>
          <div className="stack">
            <Sizes value={minutes} onChange={setMinutes} />
            <div className="row">
              <button type="button" className="btn btn-on btn-xl" onClick={() => props.onStudy({ kind: "session", domainId: d.domainId, minutes })}>
                Repasar
              </button>
            </div>
          </div>
        </section>
      )}
      {blocks(d.modules).map((b) => (
        <section key={b.name} className="era">
          <h2>
            {b.name} <span>{workshop ? `${b.topics.filter(isFull).length} de ${b.topics.length} sesiones` : countOf(b.topics.length, "tema", "temas")}</span>
          </h2>
          <div className="topics">
            {b.topics.map((m) => (
              <button key={m.key} type="button" data-full={isFull(m) || undefined} aria-current={m === next ? "step" : undefined} onClick={() => props.onOpenTopic(d.domainId, m.key)}>
                <span>
                  {isFull(m) && "✓ "}
                  {m.title}
                </span>
                <Seg known={m.remembered} of={m.cardCount} />
              </button>
            ))}
          </div>
        </section>
      ))}
    </>
  );
}
