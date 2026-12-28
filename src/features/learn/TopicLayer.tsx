// Sheet of a topic: its cards, its films and one button to study it. Its cards join the
// library when it is started.
import { useCallback, useState } from "react";
import { api } from "../../ipc/api";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { cardLang, domainLook, isWorkshop, lengthText, DOCUMENTARY } from "./labels";
import { Seg } from "./Seg";
import { Big } from "./session/Frame";
import type { StudyTarget } from "./session/SessionLayer";
import { Sizes } from "./Sizes";

export function TopicLayer(props: {
  domainId: string;
  moduleKey: string;
  minutes: number;
  onStudy: (t: StudyTarget) => void;
  onOpenCard: (id: number) => void;
  onOpenFilm: (key: string) => void;
  onClose: () => void;
}) {
  const { domainId, moduleKey } = props;
  const topic = useLoad(useCallback(() => api.getTopic(domainId, moduleKey), [domainId, moduleKey]));
  const t = topic.data;
  const [minutes, setMinutes] = useState(props.minutes);
  const lang = cardLang(domainId);
  return (
    <Layer label={t?.title ?? "Tema"} onClose={props.onClose}>
      {t ? (
        <div className="split" data-domain={domainLook(domainId)}>
          <div className="stage word-stage">
            <Big>{t.title}</Big>
          </div>
          <div className="split-info">
            <h1 className="sr-only">{t.title}</h1>
            <p className="lead">
              {t.domainName}
              {t.level ? `, ${t.level}` : ""}. Recuerdas {t.remembered} de {t.cardCount}.
            </p>
            <Seg known={t.remembered} of={t.cardCount} />
            {t.description && <p>{t.description}</p>}
            {isWorkshop(domainId) ? (
              <button type="button" className="btn-go" onClick={() => props.onStudy({ kind: "workshop", domainId, moduleKey })}>
                Ir a la sesión de 1 hora
              </button>
            ) : (
              <>
                <Sizes value={minutes} onChange={setMinutes} />
                <button type="button" className="btn-go" onClick={() => props.onStudy({ kind: "session", domainId, moduleKey, minutes })}>
                  Estudiar este tema
                </button>
              </>
            )}
            <section>
              <h2>Tarjetas</h2>
              <ul className="rows">
                {t.cards.map((c) => {
                  const body = (
                    <>
                      <b lang={lang}>{c.title}</b>
                      <span>{c.definition}</span>
                      {c.known && <em aria-label="La recuerdas">✓</em>}
                    </>
                  );
                  return (
                    <li key={c.title}>
                      {c.itemId === null ? (
                        <div className="row-line">{body}</div>
                      ) : (
                        <button type="button" onClick={() => props.onOpenCard(c.itemId!)}>
                          {body}
                        </button>
                      )}
                    </li>
                  );
                })}
              </ul>
            </section>
            {t.documentaries.length > 0 && (
              <section>
                <h2>Para ver</h2>
                <ul className="rows">
                  {t.documentaries.map((f) => (
                    <li key={f.key}>
                      <button type="button" onClick={() => props.onOpenFilm(f.key)}>
                        <b>{f.title}</b>
                        <span>{[lengthText(f), DOCUMENTARY[f.kind]].filter(Boolean).join(", ")}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
        </div>
      ) : topic.error ? (
        <div className="layer-form">
          <p className="banner banner-error" role="alert">
            {topic.error}
          </p>
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}
