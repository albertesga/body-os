// The video with its notes. When a pause is due it stops and asks first: the notes of that part
// only come back once the user has tried to remember it.
import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../../../ipc/api";
import type { PauseActivityType } from "../../../ipc/bindings/learn/PauseActivityType";
import type { PredictionOutcome } from "../../../ipc/bindings/learn/PredictionOutcome";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import type { VideoActivity } from "../../../ipc/bindings/learn/VideoActivity";
import type { VideoNoteKind } from "../../../ipc/bindings/learn/VideoNoteKind";
import type { VideoPlayer } from "../../../ipc/bindings/learn/VideoPlayer";
import type { VideoSession } from "../../../ipc/bindings/learn/VideoSession";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { clock, NOTE, optionsOf } from "../toolLabels";
import { PauseActivity } from "./PauseActivity";
import { usePlayback } from "./usePlayback";
import { VideoStage } from "./VideoStage";

/** How often the second is saved, in case the app closes. */
const SAVE_EVERY_MS = 15_000;

type Doing = { type: PauseActivityType; from: number | null; prompt: boolean };

export function Watch(props: { sheet: SourceSheet; player: VideoPlayer; session: VideoSession; at?: number; onSession: (s: VideoSession) => void; onEnded: (id: number) => void }) {
  const { session: s, onSession, player } = props;
  const playback = usePlayback(player, props.at ?? s.positionSeconds);
  const { position, running, play, pause } = playback;
  const [doing, setDoing] = useState<Doing>();
  const [ending, setEnding] = useState(false);
  const { busy, error, act, setError } = useAct();
  useTime(s, position, running, onSession, setError);

  // A pause is due: the video stops and the question comes.
  const asking = useRef(false);
  const { id, nextPauseAt } = s;
  useEffect(() => {
    if (!running || doing || nextPauseAt === null || position < nextPauseAt || asking.current) return;
    asking.current = true;
    tools
      .getVideoPause(id, position)
      .then(
        (p) => {
          if (!p) return;
          pause();
          setDoing({ type: p.activity, from: p.windowStart, prompt: true });
        },
        (e) => setError(errorMessage(e)),
      )
      .finally(() => (asking.current = false));
  }, [running, doing, nextPauseAt, position, id, pause, setError]);

  const goOn = () => {
    setDoing(undefined);
    void act(() => play(position));
  };
  const jump = (to: number) => void act(() => play(to));
  return (
    <div className="split" data-domain="study">
      <VideoStage title={s.sourceTitle} playback={playback} locked={!!doing || ending} busy={busy} onPlay={jump} onPause={pause} />
      <div className="split-info watch">
        <h1 className="sr-only">{s.sourceTitle}</h1>
        <Problem text={error} />
        {doing ? (
          <PauseActivity
            key={doing.type.key}
            sessionId={id}
            type={doing.type}
            from={doing.from}
            at={position}
            prompt={doing.prompt}
            onSaved={() => void act(() => tools.getVideoSession(id), onSession)}
            onLater={(action) =>
              void act(
                () => tools.resolveVideoPause(id, position, action),
                (next) => {
                  onSession(next);
                  goOn();
                },
              )
            }
            onDone={doing.prompt ? goOn : () => setDoing(undefined)}
          />
        ) : ending ? (
          <End session={s} position={position} onBack={() => setEnding(false)} onEnded={props.onEnded} />
        ) : (
          <>
            {s.objective && <p className="lead pre">{s.objective}</p>}
            <Notes session={s} position={position} onSession={onSession} onJump={jump} />
            <Predictions session={s} onChanged={() => void act(() => tools.getVideoSession(id), onSession)} />
            <Exercises
              domainId={s.domainId}
              onPick={(type) => {
                pause();
                setDoing({ type, from: null, prompt: false });
              }}
            />
            <Pauses session={s} position={position} onSession={onSession} />
            <Places sheet={props.sheet} player={player} onJump={jump} />
            <button
              type="button"
              className="btn-go"
              onClick={() => {
                pause();
                setEnding(true);
              }}
            >
              Terminar
            </button>
          </>
        )}
      </div>
    </div>
  );
}

/** Time only counts while the video runs, and the second it is at is saved on the way. */
function useTime(s: VideoSession, position: number, running: boolean, onSession: (s: VideoSession) => void, onError: (text: string) => void) {
  const { id } = s;
  const at = useRef(position);
  useEffect(() => {
    at.current = position;
  });
  /** What the history says now. The changes wait for each other, in order. */
  const active = useRef(s.status === "active");
  const last = useRef<Promise<unknown>>(Promise.resolve());
  const tell = useCallback(
    (on: boolean) => {
      last.current = last.current.then(async () => {
        if (active.current === on) return;
        const next = await tools.recordVideoEvent(id, on ? "resume" : "pause", at.current);
        active.current = on;
        return next;
      });
      return last.current as Promise<VideoSession | undefined>;
    },
    [id],
  );
  useEffect(() => {
    let live = true;
    tell(running).then(
      (next) => live && next && onSession(next),
      (e) => {
        last.current = Promise.resolve();
        if (live) onError(errorMessage(e));
      },
    );
    return () => {
      live = false;
    };
  }, [running, tell, onSession, onError]);
  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => void tools.touchVideo(id, at.current).catch(() => {}), SAVE_EVERY_MS);
    return () => clearInterval(t);
  }, [running, id]);
  // Leaving is a pause.
  useEffect(() => () => void tell(false).catch(() => {}), [tell]);
}

function Notes({ session: s, position, onSession, onJump }: { session: VideoSession; position: number; onSession: (s: VideoSession) => void; onJump: (to: number) => void }) {
  const [kind, setKind] = useState<VideoNoteKind>("note");
  const [body, setBody] = useState("");
  /** The minute is the one when the user started to write, not when they finished. */
  const [from, setFrom] = useState<number>();
  const { busy, error, act } = useAct();
  const at = from ?? position;
  const active = s.notes.filter((n) => !n.archivedAt);
  return (
    <section aria-label="Notas">
      <form
        className="mini-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void act(
            () => tools.addVideoNote(s.id, { at: clock(at), kind, body }),
            (next) => {
              setBody("");
              setFrom(undefined);
              onSession(next);
            },
          );
        }}
      >
        <Picks label="Qué apuntas" value={kind} onChange={setKind} options={optionsOf(NOTE)} />
        <label>
          {NOTE[kind]} en {clock(at)}
          <textarea
            rows={3}
            value={body}
            onChange={(e) => {
              setBody(e.target.value);
              setFrom(e.target.value ? at : undefined);
            }}
          />
        </label>
        <Problem text={error} />
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar
        </button>
      </form>
      {active.length > 0 && (
        <ul className="rows">
          {active.map((n) => (
            <li key={n.id} className="row-line">
              <span>
                <b>{n.body}</b> {[n.kind !== "note" && NOTE[n.kind], n.display].filter(Boolean).join(", ")}
              </span>
              <span className="row">
                {n.seconds !== null && (
                  <button type="button" className="btn-text" aria-label={`Ir a ${n.display}`} onClick={() => onJump(n.seconds!)}>
                    Ir
                  </button>
                )}
                <button type="button" className="btn-text" disabled={busy} aria-label={`Quitar «${n.body}»`} onClick={() => void act(() => tools.setVideoNoteArchived(n.id, true), onSession)}>
                  Quitar
                </button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

const GUESSED: Record<PredictionOutcome, string> = { correct: "Acerté", partial: "En parte", wrong: "No acerté" };

/** What the user guessed that would come, to say whether it did. */
function Predictions({ session, onChanged }: { session: VideoSession; onChanged: () => void }) {
  const { busy, error, act } = useAct();
  const open = session.activities.filter((a) => a.typeKey === "predict" && !a.outcome);
  if (open.length === 0) return null;
  const text = (a: VideoActivity) => {
    const r = a.response as Record<string, unknown> | null;
    return typeof r?.prediction === "string" ? r.prediction : a.label;
  };
  return (
    <section aria-label="Lo que creías que venía">
      <h2>¿Ha pasado lo que creías?</h2>
      {open.map((a) => (
        <div key={a.id} className="fb">
          <p>{text(a)}</p>
          <div className="row" role="group" aria-label={`¿Ha pasado? ${text(a)}`}>
            {(Object.keys(GUESSED) as PredictionOutcome[]).map((o) => (
              <button key={o} type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.setVideoPrediction(a.id, o), onChanged)}>
                {GUESSED[o]}
              </button>
            ))}
          </div>
        </div>
      ))}
      <Problem text={error} />
    </section>
  );
}

function Exercises({ domainId, onPick }: { domainId: string; onPick: (type: PauseActivityType) => void }) {
  const setup = useLoad(useCallback(() => tools.getVideoSetup(domainId), [domainId]));
  if (!setup.data) return null;
  return (
    <Fold summary="Pararlo y hacer algo con lo que has visto">
      <ul className="rows">
        {setup.data.types.map((t) => (
          <li key={t.key}>
            <button type="button" onClick={() => onPick(t)}>
              <b>{t.label}</b>
              <span>{t.instructions}</span>
            </button>
          </li>
        ))}
      </ul>
    </Fold>
  );
}

function Pauses({ session: s, position, onSession }: { session: VideoSession; position: number; onSession: (s: VideoSession) => void }) {
  const { busy, error, act } = useAct();
  const now = s.pauseIntervalMinutes ?? 0;
  const options = [...new Set([0, 5, 10, 15, 20, now])].sort((a, b) => a - b);
  return (
    <Fold summary={now ? `Pausas cada ${now} min${s.nextPauseAt !== null ? `, la próxima en ${clock(s.nextPauseAt)}` : ""}` : "Sin pausas"}>
      <fieldset disabled={busy} className="bare">
        <Picks
          label="Pausas"
          value={now}
          onChange={(n) => void act(() => tools.setVideoPauses(s.id, n || null, n && s.activityKeys.length === 0 ? ["pause_recall"] : null, position), onSession)}
          options={options.map((n) => ({ id: n, label: n ? `Cada ${n} min` : "Seguido" }))}
        />
      </fieldset>
      <Problem text={error} />
    </Fold>
  );
}

/** Marks and transcript, to go to a place of the video. */
function Places({ sheet, player, onJump }: { sheet: SourceSheet; player: VideoPlayer; onJump: (to: number) => void }) {
  return (
    <>
      {player.markers.length > 0 && (
        <Fold summary="Marcas">
          <ul className="rows">
            {player.markers.map((m) => (
              <li key={m.id}>
                <button type="button" onClick={() => onJump(m.seconds)}>
                  <b>
                    {m.display} {m.label}
                  </b>
                  <span>{m.notes}</span>
                </button>
              </li>
            ))}
          </ul>
        </Fold>
      )}
      {sheet.transcripts.map((t) => (
        <Fold key={t.attachmentId} summary={t.title || "Transcripción"}>
          <ul className="pieces">
            {t.segments.map((g) => (
              <li key={g.id}>
                <button type="button" disabled={g.startSeconds === null} onClick={() => onJump(g.startSeconds!)}>
                  <b>{g.startDisplay}</b>
                  <span>
                    {g.speaker && `${g.speaker}: `}
                    {g.text}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </Fold>
      ))}
    </>
  );
}

function End(props: { session: VideoSession; position: number; onBack: () => void; onEnded: (id: number) => void }) {
  const [text, setText] = useState("");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.finishVideo(props.session.id, text, props.position), (c) => props.onEnded(c.session.id));
      }}
    >
      <h2>¿Con qué te quedas?</h2>
      <label>
        Con tus palabras
        <textarea rows={4} value={text} placeholder="Puedes dejarlo en blanco" onChange={(e) => setText(e.target.value)} />
      </label>
      <Problem text={error} />
      <button type="submit" className="btn-go" disabled={busy}>
        Terminar el vídeo
      </button>
      <button type="button" className="btn-text" onClick={props.onBack}>
        Seguir viéndolo
      </button>
    </form>
  );
}
