// Something to remember, written in seconds from any screen. Only the text is needed; the rest
// is folded and can be added later.
import { useState } from "react";
import { EmptyState } from "../../../app/EmptyState";
import type { Capture } from "../../../ipc/bindings/learn/Capture";
import type { CaptureInput } from "../../../ipc/bindings/learn/CaptureInput";
import type { CaptureKind } from "../../../ipc/bindings/learn/CaptureKind";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { CAPTURE, optionsOf } from "../toolLabels";
import { useLearnState } from "../useLearnState";

const EMPTY: CaptureInput = { kind: "text", content: "", title: "", domainId: null, sourceId: null, sourceNote: "", url: "", timestamp: null, notes: "", examples: [] };
const inputOf = (c: Capture): CaptureInput => ({
  kind: c.kind, content: c.content, title: c.title, domainId: c.domainId, sourceId: c.sourceId, sourceNote: c.sourceNote, url: c.url, timestamp: c.timestampDisplay, notes: c.notes, examples: c.examples,
});

type Props = { note?: Capture; onSaved: (note: Capture) => void; onClose: () => void };

export function JotLayer(props: Props) {
  const learn = useLearnState();
  return (
    // What is typed here is not for the screen below: a session answers to numbers and Enter.
    <div onKeyDown={(e) => e.stopPropagation()}>
      <Layer label={props.note ? "Editar apunte" : "Apuntar"} onClose={props.onClose}>
        {learn.data?.status === "ready" ? (
          <Form {...props} state={learn.data} />
        ) : learn.data ? (
          <div className="layer-form">
            <EmptyState title="Todavía no se puede apuntar">{learn.data.message ?? "Primero elige qué quieres estudiar, en Camino."}</EmptyState>
          </div>
        ) : learn.error ? (
          <div className="layer-form">
            <Problem text={learn.error} />
          </div>
        ) : (
          <p className="loading">Cargando…</p>
        )}
      </Layer>
    </div>
  );
}

const allSources = () => tools.listSources({ query: null, kind: null, scope: "own", includeArchived: false, limit: 200, offset: null });

function Form({ note, state, onSaved, onClose }: Props & { state: LearnState }) {
  const [c, setC] = useState<CaptureInput>(note ? inputOf(note) : EMPTY);
  const [examples, setExamples] = useState((note?.examples ?? []).join("\n"));
  const { busy, error, act } = useAct();
  const sources = useLoad(allSources);
  const set = (patch: Partial<CaptureInput>) => setC((x) => ({ ...x, ...patch }));
  const save = () => act(() => tools.saveCapture(note?.id ?? null, { ...c, timestamp: c.timestamp?.trim() || null, examples: examples.split("\n").filter((e) => e.trim()) }), onSaved);
  return (
    <form
      className="card-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
          e.preventDefault();
          void save();
        }
      }}
    >
      <h1>{note ? "Editar apunte" : "Apuntar"}</h1>
      <label>
        Qué quieres recordar
        <textarea autoFocus data-autofocus rows={4} value={c.content} onChange={(e) => set({ content: e.target.value })} />
      </label>
      <Fold summary="Más detalles">
        <div className="stack">
          <div className="pair">
            <label>
              Qué es
              <select value={c.kind} onChange={(e) => set({ kind: e.target.value as CaptureKind })}>
                {optionsOf(CAPTURE).map((o) => (
                  <option key={o.id} value={o.id}>
                    {o.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Tema
              <select value={c.domainId ?? ""} onChange={(e) => set({ domainId: e.target.value || null })}>
                <option value="">Sin decidir</option>
                {state.domains.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <label>
            Título
            <input value={c.title} onChange={(e) => set({ title: e.target.value })} />
          </label>
          <div className="pair">
            <label>
              Enlace
              <input type="url" value={c.url} onChange={(e) => set({ url: e.target.value })} />
            </label>
            <label>
              Minuto, si es un vídeo
              <input value={c.timestamp ?? ""} placeholder="12:30" onChange={(e) => set({ timestamp: e.target.value })} />
            </label>
          </div>
          <div className="pair">
            {(sources.data?.length ?? 0) > 0 && (
              <label>
                De una fuente tuya
                <select value={c.sourceId ?? ""} onChange={(e) => set({ sourceId: e.target.value ? Number(e.target.value) : null })}>
                  <option value="">Ninguna</option>
                  {sources.data!.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.title}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {c.sourceId === null && (
              <label>
                Dónde lo has visto
                <input value={c.sourceNote} placeholder="Un pódcast, una conversación…" onChange={(e) => set({ sourceNote: e.target.value })} />
              </label>
            )}
          </div>
          <label>
            Ejemplos
            <textarea rows={2} value={examples} placeholder="Uno en cada línea" onChange={(e) => setExamples(e.target.value)} />
          </label>
          <label>
            Notas
            <textarea rows={2} value={c.notes} onChange={(e) => set({ notes: e.target.value })} />
          </label>
        </div>
      </Fold>
      <footer>
        <Problem text={error} />
        <button type="button" className="btn-text" onClick={onClose}>
          Cancelar
        </button>
        <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
          {busy ? "Guardando…" : "Guardar"}
        </button>
      </footer>
    </form>
  );
}
