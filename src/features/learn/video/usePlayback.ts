// Where a video is. The app knows it for the ones of this computer. For the rest it cannot
// (that would mean loading code of the platform), so a clock runs along and the user adjusts it.
import { useCallback, useEffect, useRef, useState } from "react";
import type { VideoPlayer } from "../../../ipc/bindings/learn/VideoPlayer";
import { tools } from "../../../ipc/learnTools";

export type Playback = ReturnType<typeof usePlayback>;

/** Seconds counted from a starting point. It uses the hour, so a slow timer does not drift. */
function useClock(from: number) {
  const [base, setBase] = useState(from);
  const [since, setSince] = useState<number>();
  const [now, setNow] = useState(0);
  useEffect(() => {
    if (since === undefined) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [since]);
  const position = since === undefined ? base : base + Math.max(0, Math.floor((now - since) / 1000));
  const start = useCallback((at: number) => {
    setBase(at);
    setNow(Date.now());
    setSince(Date.now());
  }, []);
  const stop = useCallback((at: number) => {
    setBase(at);
    setSince(undefined);
  }, []);
  return { position, running: since !== undefined, start, stop };
}

export function usePlayback(player: VideoPlayer, from: number) {
  const sourceId = player.source.id;
  const kind = player.video.location === "local" ? "file" : player.youtubeId ? "youtube" : "outside";
  const element = useRef<HTMLVideoElement>(null);
  const attach = useCallback((video: HTMLVideoElement | null) => {
    element.current = video;
  }, []);
  const clock = useClock(from);
  const [film, setFilm] = useState({ position: from, running: false });
  /** Page or file on screen. */
  const [address, setAddress] = useState<string>();
  /** Times it was sent to a second: the same page again has to be loaded again. */
  const [jumps, setJumps] = useState(0);
  const position = kind === "file" ? film.position : clock.position;
  const running = kind === "file" ? film.running : clock.running;

  /** Shows the video at a second. It can fail: no file, or the videos of the internet are off. */
  const play = useCallback(
    async (at: number) => {
      const second = Math.max(0, Math.floor(at));
      if (kind === "outside") {
        await tools.openSource(sourceId, null);
        return clock.start(second);
      }
      if (kind === "file" && address && element.current) {
        element.current.currentTime = second;
        return element.current.play();
      }
      setAddress((await tools.getVideoAddress(sourceId, second)).url);
      setJumps((n) => n + 1);
      if (kind === "youtube") clock.start(second);
      else setFilm((f) => ({ ...f, position: second }));
    },
    [kind, sourceId, address, clock],
  );

  /** Stops it for real. A page of YouTube cannot be told to stop, so it is taken away. */
  const pause = useCallback(() => {
    if (kind === "file") return element.current?.pause();
    clock.stop(clock.position);
    setAddress(undefined);
  }, [kind, clock]);

  /** Corrects the clock, without moving the video. */
  const adjust = useCallback((to: number) => (clock.running ? clock.start(Math.max(0, to)) : clock.stop(Math.max(0, to))), [clock]);

  return { kind, address, jumps, attach, position, running, play, pause, adjust, setFilm };
}
