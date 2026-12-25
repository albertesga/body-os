// Cards from a file: what would come out of it, before anything is saved.
import { useState } from "react";
import type { ImportChoice } from "../../../ipc/bindings/learn/ImportChoice";
import type { ImportSummary } from "../../../ipc/bindings/learn/ImportSummary";
import type { PreviewCard } from "../../../ipc/bindings/learn/PreviewCard";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { cardsText, countOf } from "../labels";

const MARKDOWN = `# Break the ice
dominio: Inglés
tipo: Expresión
etiquetas: conversación

## Definición
Romper el hielo.

## Ejemplos
- He told a joke to break the ice.`;
const CSV = `título,dominio,tipo,definición
Break the ice,Inglés,Expresión,Romper el hielo`;

export function ImportCards({ domains }: { domains: { id: string; name: string }[] }) {
  const [choice, setChoice] = useState<ImportChoice | null>(null);
  const [done, setDone] = useState<ImportSummary>();
  const { busy, error, act } = useAct();
  const pick = () => {
    setDone(undefined);
    return act(tools.pickImport, setChoice);
  };
  return (
    <section>
      <h3>Importar tarjetas</h3>
      <Problem text={error} />
      {choice ? (
        <Preview
          key={choice.choice}
          choice={choice}
          domains={domains}
          onDone={(s) => {
            setDone(s);
            setChoice(null);
          }}
          onCancel={() => setChoice(null)}
        />
      ) : (
        <>
          <p>De un fichero Markdown, CSV o JSON. Primero ves qué saldría y eliges.</p>
          {done && (
            <p className="banner banner-ok" role="status">
              {done.created === 1 ? "Una tarjeta añadida." : `${cardsText(done.created)} añadidas.`}
            </p>
          )}
          <button type="button" className="btn" disabled={busy} onClick={() => void pick()}>
            Elegir un fichero
          </button>
          <Fold summary="Cómo tiene que ser el fichero">
            <p>En Markdown, cada tarjeta empieza con «#» y su título:</p>
            <pre>{MARKDOWN}</pre>
            <p>En CSV, una tarjeta en cada fila:</p>
            <pre>{CSV}</pre>
          </Fold>
        </>
      )}
    </section>
  );
}

const why = (c: PreviewCard): string => {
  const d = c.duplicate;
  if (!d) return "";
  if (d.kind === "in_file") return `Está dos veces en el fichero (${d.position ?? d.title}).`;
  return d.kind === "exact" ? `Ya tienes «${d.title}».` : `Se parece a «${d.title}», que ya tienes.`;
};

function Preview(props: { choice: ImportChoice; domains: { id: string; name: string }[]; onDone: (s: ImportSummary) => void; onCancel: () => void }) {
  const { cards, errors, warnings, fileName } = props.choice.preview;
  const [chosen, setChosen] = useState(() => new Set(cards.filter((c) => c.defaultDecision === "create").map((c) => c.index)));
  const { busy, error, act } = useAct();
  const toggle = (index: number) => {
    const next = new Set(chosen);
    if (!next.delete(index)) next.add(index);
    setChosen(next);
  };
  const save = () =>
    act(
      () =>
        tools.commitImport(
          props.choice.choice,
          cards.map((c) => ({ index: c.index, decision: chosen.has(c.index) ? "create" : "skip" })),
        ),
      props.onDone,
    );
  return (
    <div className="file-preview" role="group" aria-label={`Lo que hay en ${fileName}`}>
      <p>
        <b>{fileName}</b>: {cards.length === 0 ? "ninguna tarjeta que se pueda añadir" : `${cardsText(cards.length)} que se pueden añadir`}
        {errors.length > 0 && ` y ${countOf(errors.length, "con un problema", "con problemas")}`}.
      </p>
      {warnings.map((w) => (
        <p key={w} className="muted">
          {w}.
        </p>
      ))}
      {errors.length > 0 && (
        <ul aria-label="Lo que no se puede añadir">
          {errors.map((e, i) => (
            <li key={i}>
              {e.position}: {e.message}
            </li>
          ))}
        </ul>
      )}
      <ul className="rows" aria-label="Tarjetas del fichero">
        {cards.map((c) => (
          <li key={c.index}>
            <label className="wk-check">
              <input type="checkbox" checked={chosen.has(c.index)} onChange={() => toggle(c.index)} />
              <span>
                <b>{c.title}</b> {[props.domains.find((d) => d.id === c.domainId)?.name ?? c.domainId, c.newCardType ? `${c.cardTypeLabel}, un tipo nuevo` : c.cardTypeLabel].join(", ")}
                {why(c) && <em>{why(c)}</em>}
                {c.warnings.map((w) => (
                  <em key={w}>{w}.</em>
                ))}
              </span>
            </label>
          </li>
        ))}
      </ul>
      <Problem text={error} />
      <div className="row">
        <button type="button" className="btn btn-primary" disabled={busy || chosen.size === 0} onClick={() => void save()}>
          {chosen.size === 0 ? "Añadir" : `Añadir ${cardsText(chosen.size)}`}
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </div>
  );
}
