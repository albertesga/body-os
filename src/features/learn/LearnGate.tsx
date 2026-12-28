// Door of every screen of Aprender: its setup the first time, and why it cannot be used when
// its data does not open. The rest of the app never waits for it.
import { useState, type ReactNode } from "react";
import { EmptyState } from "../../app/EmptyState";
import { api } from "../../ipc/api";
import type { LearnState } from "../../ipc/bindings/LearnState";
import { useLoad } from "../../shared/useLoad";
import { domainLook, sizeText, topicWord } from "./labels";
import { LearnSetup } from "./LearnSetup";
import type { StudyTarget } from "./session/SessionLayer";
import { Sizes } from "./Sizes";
import { useLearnState } from "./useLearnState";

type Props = { title: string; onStudy: (t: StudyTarget) => void; children: (state: LearnState) => ReactNode };

export function LearnGate(props: Props) {
  const learn = useLearnState();
  const [fresh, setFresh] = useState(false);
  const s = learn.data;
  const page = (body: ReactNode) => (
    <main className="page page-pad">
      <header className="page-head">
        <h1>{props.title}</h1>
      </header>
      {body}
    </main>
  );
  if (!s)
    return learn.error ? (
      page(
        <p className="banner banner-error" role="alert">
          {learn.error}
        </p>,
      )
    ) : (
      <p className="loading">Cargando…</p>
    );
  if (s.status === "unavailable") return page(<EmptyState title="Aprender no se puede abrir">{s.message}</EmptyState>);
  if (s.status === "needs_setup")
    return (
      <LearnSetup
        state={s}
        onDone={(_, adopted) => {
          setFresh(!adopted);
          learn.reload();
        }}
      />
    );
  if (fresh) return <FirstSession onStudy={props.onStudy} onLater={() => setFresh(false)} />;
  return props.children(s);
}

/** What comes after the setup: the first session, one tap away. */
function FirstSession(props: { onStudy: (t: StudyTarget) => void; onLater: () => void }) {
  const today = useLoad(api.getStudyToday);
  const [minutes, setMinutes] = useState<number>();
  const plan = today.data?.plan;
  const d = plan?.domains.find((x) => x.domainId === plan.suggestedDomainId) ?? plan?.domains[0];
  if (!plan && !today.error) return <p className="loading">Cargando…</p>;
  const workshop = d?.workshop;
  const size = minutes ?? plan?.defaultMinutes ?? 5;
  return (
    <main className="page">
      <section className="hero" data-domain={domainLook(d?.domainId ?? null)} aria-label="Tu primera sesión">
        <div className="hero-text">
          <p>Ya está todo listo</p>
          <div>
            <h1>{d ? `Empieza con ${d.name}` : "Aprender está listo"}</h1>
            <p className="lead">{today.error ?? (workshop ? `${workshop.title}, 1 hora de vídeo y práctica` : sizeText(d?.sizes.find((x) => x.minutes === size)))}</p>
          </div>
          {d && !workshop && <Sizes value={size} onChange={setMinutes} />}
          <div className="row">
            {d && (
              <button type="button" className="btn btn-on btn-xl" onClick={() => props.onStudy(workshop ? { kind: "workshop", domainId: d.domainId, moduleKey: workshop.moduleKey } : { kind: "session", domainId: d.domainId, minutes: size })}>
                Empezar sesión
              </button>
            )}
            <button type="button" className="btn btn-outline" onClick={props.onLater}>
              Ahora no
            </button>
          </div>
        </div>
        <div className="hero-art hero-word">{(workshop?.title ?? d?.moduleTitle) && <p className="big">{topicWord(workshop?.title ?? d!.moduleTitle!)}</p>}</div>
      </section>
    </main>
  );
}
