// Creates or edits a source. Only what the user writes is kept: the app downloads nothing.
import { useState } from "react";
import type { ChosenFile } from "../../../ipc/bindings/learn/ChosenFile";
import type { LearningSourceInput } from "../../../ipc/bindings/learn/LearningSourceInput";
import type { SourceKind } from "../../../ipc/bindings/learn/SourceKind";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import type { VideoKind } from "../../../ipc/bindings/learn/VideoKind";
import type { VideoPlace } from "../../../ipc/bindings/learn/VideoPlace";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { optionsOf, SOURCE, VIDEO } from "../toolLabels";

const EMPTY: LearningSourceInput = { kind: "book", title: "", author: "", url: "", publisher: "", publishedOn: "", reliabilityNotes: "", mediaKind: "", summary: "", mainConcepts: [], personalNotes: "" };

export function SourceForm(props: { sheet?: SourceSheet; onSaved: (sheet: SourceSheet) => void; onClose: () => void }) {
  const old = props.sheet?.detail.source;
  const saved = props.sheet?.player?.video;
  const [c, setC] = useState<LearningSourceInput>(() => {
    if (!old) return EMPTY;
    const { kind, title, author, url, publisher, publishedOn, reliabilityNotes, mediaKind, summary, mainConcepts, personalNotes } = old;
    return { kind, title, author, url, publisher, publishedOn, reliabilityNotes, mediaKind, summary, mainConcepts, personalNotes };
  });
  const [ideas, setIdeas] = useState(c.mainConcepts.join("\n"));
  const [video, setVideo] = useState({ kind: saved?.videoKind ?? ("other" as VideoKind), duration: saved?.durationDisplay ?? "", language: saved?.language ?? "" });
  const [here, setHere] = useState(saved?.location === "local");
  const [file, setFile] = useState<ChosenFile>();
  const { busy, error, act, setError } = useAct();
  const set = (patch: Partial<LearningSourceInput>) => setC((x) => ({ ...x, ...patch }));
  const isVideo = c.kind === "video";
  const fileName = file?.name ?? saved?.fileName;

  const save = () => {
    if (isVideo && here && !fileName) return setError("Elige el fichero del vídeo.");
    const place: VideoPlace = !here ? { at: "web" } : file ? { at: "chosen", choice: file.choice } : { at: "same_file" };
    const content: LearningSourceInput = {
      ...c,
      url: isVideo && here ? "" : c.url.trim(),
      mainConcepts: ideas.split("\n").map((x) => x.trim()).filter(Boolean),
      mediaKind: !isVideo ? "" : video.kind === "interview" ? "other" : video.kind,
    };
    void act(() => tools.saveSource({ id: old?.id ?? null, content, video: isVideo ? { ...video, place } : null }), props.onSaved);
  };
  return (
    <Layer label={old ? "Editar fuente" : "Nueva fuente"} onClose={props.onClose}>
      <form
        className="card-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <h1>{old ? "Editar fuente" : "Nueva fuente"}</h1>
        <div className="pair">
          <label>
            Qué es
            <select value={c.kind} onChange={(e) => set({ kind: e.target.value as SourceKind })}>
              {optionsOf(SOURCE).map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </select>
          </label>
          {isVideo && (
            <label>
              Tipo de vídeo
              <select value={video.kind} onChange={(e) => setVideo({ ...video, kind: e.target.value as VideoKind })}>
                {optionsOf(VIDEO).map((o) => (
                  <option key={o.id} value={o.id}>
                    {o.label}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
        <label>
          Título
          <input data-autofocus value={c.title} onChange={(e) => set({ title: e.target.value })} />
        </label>
        {isVideo && (
          <Picks
            label="Dónde está el vídeo"
            value={here ? "here" : "web"}
            onChange={(id) => setHere(id === "here")}
            options={[
              { id: "web", label: "En internet" },
              { id: "here", label: "En este ordenador" },
            ]}
          />
        )}
        {isVideo && here ? (
          <div className="row">
            <button type="button" className="btn" disabled={busy} onClick={() => void act(tools.pickVideo, (f) => f && setFile(f))}>
              {fileName ? "Elegir otro vídeo" : "Elegir el vídeo"}
            </button>
            <p>{fileName ?? "No se copia: la app recuerda dónde está."}</p>
          </div>
        ) : (
          <label>
            Enlace
            <input type="url" value={c.url} onChange={(e) => set({ url: e.target.value })} />
          </label>
        )}
        <div className="pair">
          <label>
            Autor
            <input value={c.author} onChange={(e) => set({ author: e.target.value })} />
          </label>
          {isVideo && (
            <label>
              Duración
              <input value={video.duration} placeholder="1:05:00" onChange={(e) => setVideo({ ...video, duration: e.target.value })} />
            </label>
          )}
        </div>
        <label>
          Ideas principales
          <textarea rows={3} value={ideas} placeholder="Una en cada línea" onChange={(e) => setIdeas(e.target.value)} />
        </label>
        <Fold summary="Más detalles">
          <div className="stack">
            <label>
              Resumen, con tus palabras
              <textarea rows={3} value={c.summary} onChange={(e) => set({ summary: e.target.value })} />
            </label>
            <label>
              Notas
              <textarea rows={3} value={c.personalNotes} onChange={(e) => set({ personalNotes: e.target.value })} />
            </label>
            <div className="pair">
              <label>
                {isVideo ? "Canal" : "Editorial o medio"}
                <input value={c.publisher} onChange={(e) => set({ publisher: e.target.value })} />
              </label>
              <label>
                Fecha de publicación
                <input value={c.publishedOn} onChange={(e) => set({ publishedOn: e.target.value })} />
              </label>
            </div>
            {isVideo && (
              <label>
                Idioma
                <input value={video.language} placeholder="es, en…" onChange={(e) => setVideo({ ...video, language: e.target.value })} />
              </label>
            )}
            <label>
              Hasta qué punto te fías
              <textarea rows={2} value={c.reliabilityNotes} onChange={(e) => set({ reliabilityNotes: e.target.value })} />
            </label>
          </div>
        </Fold>
        <footer>
          <Problem text={error} />
          <button type="button" className="btn-text" onClick={props.onClose}>
            Cancelar
          </button>
          <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
            {busy ? "Guardando…" : "Guardar"}
          </button>
        </footer>
      </form>
    </Layer>
  );
}
