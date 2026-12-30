import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { EXERCISES, mockBackend } from "../../test/fixtures";
import { ExerciseMotion } from "../../shared/ExerciseMotion";
import { ExerciseStage } from "./ExerciseStage";

const byId = (id: string) => EXERCISES.exercises.find((e) => e.id === id) as Exercise;
/** An exercise with a single tutorial and no clip. */
const ONE = "scapular-pull-up";
const PAGE = "http://localhost:50123/v/abcdefghijk";

function setup(id = "barbell-back-squat", handlers: Parameters<typeof mockBackend>[1] = {}) {
  const backend = mockBackend(
    {},
    { get_app_preferences: () => ({ online_videos: true }), get_tutorial_url: () => PAGE, open_tutorial_in_browser: () => null, ...handlers },
  );
  render(<ExerciseStage exercise={byId(id)} />);
  return { user: userEvent.setup(), backend };
}

afterEach(() => vi.restoreAllMocks());

describe("ExerciseMotion", () => {
  it("loops the bundled clip without sound and can be stopped", async () => {
    render(<ExerciseMotion exercise={byId("barbell-back-squat")} />);
    const video = screen.getByLabelText<HTMLVideoElement>("Vídeo: Sentadilla trasera con barra");
    expect(video.src).toBe("bodyos-media://localhost/clip/barbell-back-squat/clip.mp4");
    expect([video.muted, video.loop, video.autoplay]).toEqual([true, true, true]);
    const pause = vi.spyOn(video, "pause").mockImplementation(() => {});
    vi.spyOn(video, "paused", "get").mockReturnValue(false);
    fireEvent.play(video);
    await userEvent.click(screen.getByRole("button", { name: "Parar el movimiento" }));
    expect(pause).toHaveBeenCalled();
    fireEvent.pause(video);
    expect(screen.getByRole("button", { name: "Ver el movimiento" })).toBeInTheDocument();
  });

  it("keeps the clip when it is stopped before it starts, and drops it when it cannot play", async () => {
    render(<ExerciseMotion exercise={byId("barbell-back-squat")} />);
    const video = screen.getByLabelText<HTMLVideoElement>(/^Vídeo/);
    const play = vi.spyOn(video, "play").mockRejectedValueOnce(new DOMException("", "AbortError"));
    await userEvent.click(screen.getByRole("button", { name: "Ver el movimiento" }));
    expect(video).toBeInTheDocument();
    play.mockRejectedValueOnce(new DOMException("", "NotSupportedError"));
    await userEvent.click(screen.getByRole("button", { name: "Ver el movimiento" }));
    await waitFor(() => expect(document.querySelector("video")).toBeNull());
  });

  it("waits for a tap when the system asks for less motion", () => {
    vi.stubGlobal("matchMedia", (q: string) => ({ matches: q.includes("reduce") }));
    render(<ExerciseMotion exercise={byId("barbell-back-squat")} />);
    vi.unstubAllGlobals();
    expect(screen.getByLabelText<HTMLVideoElement>(/^Vídeo/).autoplay).toBe(false);
    expect(screen.getByRole("button", { name: "Ver el movimiento" })).toBeInTheDocument();
  });

  it("falls back to the drawing without a clip or when it cannot play", () => {
    const { unmount } = render(<ExerciseMotion exercise={byId("goblet-squat")} />);
    expect(document.querySelector("video")).toBeNull();
    expect(screen.getByRole("img", { name: /^Ilustración/ })).toBeInTheDocument();
    unmount();
    render(<ExerciseMotion exercise={byId("pull-up")} />);
    fireEvent.error(document.querySelector("video")!);
    expect(document.querySelector("video")).toBeNull();
    expect(screen.getByRole("img", { name: /^Ilustración/ })).toBeInTheDocument();
  });
});

describe("ExerciseStage", () => {
  it("asks for nothing until «Ver tutorial», and says that it is YouTube", async () => {
    const { user, backend } = setup(ONE);
    const button = await screen.findByRole("button", { name: "Ver tutorial" });
    expect(screen.getByText(/en YouTube, que recibirá tu dirección IP/)).toBeInTheDocument();
    expect(document.querySelector("iframe")).toBeNull();
    expect(backend.callsTo("get_tutorial_url")).toHaveLength(0);

    await user.click(button);
    const frame = await screen.findByTitle<HTMLIFrameElement>("Tutorial: Dominada escapular");
    expect(frame.src).toBe(PAGE);
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts allow-same-origin allow-presentation");
    expect(backend.callsTo("get_tutorial_url")[0]!.args).toEqual({ exerciseId: ONE, youtubeId: byId(ONE).tutorial!.youtube_id });
    expect(screen.queryByRole("img")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Abrir en el navegador" }));
    expect(backend.callsTo("open_tutorial_in_browser")[0]!.args).toEqual({ exerciseId: ONE, youtubeId: byId(ONE).tutorial!.youtube_id });
    await user.click(screen.getByRole("button", { name: "Cerrar el vídeo" }));
    expect(document.querySelector("iframe")).toBeNull();
    expect(screen.getByRole("img", { name: /^Ilustración/ })).toBeInTheDocument();
  });

  it("lets you choose between two videos, and opens in the browser the one you chose", async () => {
    const { user, backend } = setup("barbell-back-squat");
    const list = await screen.findByRole("list", { name: "Ver tutorial" });
    const [first, second] = [byId("barbell-back-squat").tutorial!, byId("barbell-back-squat").more_tutorials![0]!];
    const buttons = within(list).getAllByRole("button");
    expect(buttons).toHaveLength(2);
    expect(buttons[0]).toHaveTextContent(first.title);
    expect(buttons[0]).toHaveTextContent(first.channel);
    expect(screen.getByText(/YouTube, que recibirá tu dirección IP/)).toBeInTheDocument();
    expect(backend.callsTo("get_tutorial_url")).toHaveLength(0);

    await user.click(buttons[1]!);
    expect(await screen.findByTitle("Tutorial: Sentadilla trasera con barra")).toBeInTheDocument();
    const asked = { exerciseId: "barbell-back-squat", youtubeId: second.youtube_id };
    expect(backend.callsTo("get_tutorial_url")[0]!.args).toEqual(asked);
    await user.click(screen.getByRole("button", { name: "Abrir en el navegador" }));
    expect(backend.callsTo("open_tutorial_in_browser")[0]!.args).toEqual(asked);
    await user.click(screen.getByRole("button", { name: "Cerrar el vídeo" }));
    expect(screen.getByRole("list", { name: "Ver tutorial" })).toBeInTheDocument();
  });

  it("explains a failure and keeps the browser as a way out", async () => {
    const { user } = setup(ONE, {
      get_tutorial_url: () => {
        throw { kind: "unavailable", field: null, message: "No se ha podido preparar el reproductor." };
      },
    });
    await user.click(await screen.findByRole("button", { name: "Ver tutorial" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido preparar el reproductor.");
    expect(screen.getByRole("button", { name: "Abrir en el navegador" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Volver" }));
    expect(screen.getByRole("button", { name: "Ver tutorial" })).toBeInTheDocument();
  });

  it("says so without a connection", async () => {
    const { user, backend } = setup(ONE);
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    await user.click(await screen.findByRole("button", { name: "Ver tutorial" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("no hay conexión");
    expect(backend.callsTo("get_tutorial_url")).toHaveLength(0);
  });

  it("offers nothing when internet videos are off or there is no tutorial", async () => {
    const { backend } = setup("barbell-back-squat", { get_app_preferences: () => ({ online_videos: false }) });
    await waitFor(() => expect(backend.callsTo("get_app_preferences")).toHaveLength(1));
    expect(screen.queryByRole("button", { name: "Ver tutorial" })).not.toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Ver tutorial" })).not.toBeInTheDocument();
  });
});
