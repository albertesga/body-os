import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { MUSIC } from "../../../test/workshopFixtures";
import { FocusLayer } from "../focus/FocusLayer";
import { PathScreen } from "../PathScreen";
import { StudyHero } from "../../today/StudyHero";
import { api } from "../../../ipc/api";
import type { StudyBlock } from "../../../ipc/bindings/StudyBlock";
import { WorkshopLayer } from "./WorkshopLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const ready = () => waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
const block: StudyBlock = { id: 7, domain_id: MUSIC.id, date: "2026-12-10", start_min: 1200, duration_min: 60, status: "pending", title: MUSIC.name };

async function open(o: { done?: number; moduleKey?: string; blockId?: number; handlers?: Handlers } = {}) {
  const b = learnBackend(o.handlers, { music: o.done ?? 0, blocks: [block] });
  const onExit = vi.fn();
  const view = render(<WorkshopLayer target={{ domainId: MUSIC.id, moduleKey: o.moduleKey, blockId: o.blockId }} onExit={onExit} />);
  await ready();
  return { ...b, onExit, view };
}

describe("A workshop session", () => {
  it("goes from the video to the practice and the close, and the week keeps it as done", async () => {
    const { user, backend, learn, onExit } = await open({ blockId: 7 });
    expect(screen.getByRole("heading", { level: 1, name: "Conoce Live" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Ver «/ })).not.toBeInTheDocument();
    await user.click(button("Empezar"));
    // The video waits for the user: nothing has been asked of the internet.
    await screen.findByRole("button", { name: /^Ver «/ });
    expect(document.querySelector("iframe")).toBeNull();
    expect(backend.callsTo("learn_get_documentary_player")).toHaveLength(0);
    await user.click(button("Pasar a la práctica"));
    const steps = await screen.findAllByRole("checkbox");
    expect(steps.length).toBeGreaterThanOrEqual(4);
    await user.click(steps[0]!);
    await user.click(button("He terminado la práctica"));
    await user.type(await screen.findByLabelText("Apuntes para la próxima sesión"), "Listo");
    await user.click(button("Terminar la sesión"));
    expect(await screen.findByText(/^Tienes:/)).toBeInTheDocument();
    expect(learn.workshops.notes["mp-01"]).toBe("Listo");
    expect(learn.state.blocks[0]!.status).toBe("done");
    await user.click(button("Listo"));
    expect(onExit).toHaveBeenCalled();
  });

  it("comes back halfway with the steps ticked and what was written", async () => {
    const first = await open();
    const { user } = first;
    await user.click(button("Empezar"));
    await user.click(await screen.findByRole("button", { name: "Saltar el vídeo" }));
    const steps = await screen.findAllByRole("checkbox");
    await user.click(steps[2]!);
    await user.click(steps[0]!);
    await user.type(screen.getByLabelText("Apuntes para la próxima sesión"), "Nocturna");
    await user.click(button("Parar y salir"));
    await waitFor(() => expect(first.onExit).toHaveBeenCalled());
    first.view.unmount();

    // From the session left halfway of Practicar too.
    render(<FocusLayer state={first.learn.state.learn} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    await user.click(await screen.findByRole("button", { name: "Seguir" }));
    const again = await screen.findAllByRole("checkbox");
    expect(again.map((c) => (c as HTMLInputElement).checked).slice(0, 4)).toEqual([true, false, true, false]);
    expect(screen.getByLabelText("Apuntes para la próxima sesión")).toHaveValue("Nocturna");
  });

  it("without the practice it is not done", async () => {
    const { user, learn } = await open({ blockId: 7 });
    await user.click(button("Empezar"));
    await user.click(await screen.findByRole("button", { name: "Dejarlo aquí" }));
    await user.click(button("Terminar la sesión"));
    expect(await screen.findByText(/^Sin la práctica no se da por hecha/)).toBeInTheDocument();
    expect(learn.state.blocks[0]!.status).toBe("pending");
    expect(learn.workshops.done.size).toBe(0);
  });

  it("says when the video cannot be seen, and the practice goes on", async () => {
    const { user } = await open({
      handlers: {
        learn_get_documentary_player: () => {
          throw { kind: "not_found", field: null, message: "Este vídeo ya no está disponible." };
        },
      },
    });
    await user.click(button("Empezar"));
    await user.click(await screen.findByRole("button", { name: /^Ver «/ }));
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    await user.click(button("Pasar a la práctica"));
    expect((await screen.findAllByRole("checkbox")).length).toBeGreaterThanOrEqual(4);
  });

  it("shows what was written in the same song, and what to use without a device", async () => {
    const b = await open({ done: 6, moduleKey: "mp-07" });
    b.view.unmount();
    b.learn.workshops.notes["mp-06"] = "Nocturna, 130 bpm, la menor";
    const { rerender } = render(<WorkshopLayer key="7" target={{ domainId: MUSIC.id, moduleKey: "mp-07" }} onExit={vi.fn()} />);
    expect(await screen.findByText("Nocturna, 130 bpm, la menor")).toBeInTheDocument();
    rerender(<WorkshopLayer key="36" target={{ domainId: MUSIC.id, moduleKey: "mp-36" }} onExit={vi.fn()} />);
    await b.user.click(await screen.findByRole("button", { name: "Empezar" }));
    await b.user.click(await screen.findByRole("button", { name: "Saltar el vídeo" }));
    expect(await screen.findByText("Si tu edición de Live no lo trae:")).toBeInTheDocument();
  });

  it("sends to the one left halfway before starting another", async () => {
    const b = await open();
    await b.user.click(button("Empezar"));
    await screen.findByRole("button", { name: "Pasar a la práctica" });
    b.view.unmount();
    render(<WorkshopLayer target={{ domainId: MUSIC.id, moduleKey: "mp-09" }} onExit={vi.fn()} />);
    expect(await screen.findByText(/Tienes a medias «Conoce Live»/)).toBeInTheDocument();
    await b.user.click(button("Seguir con «Conoce Live»"));
    expect(await screen.findByRole("button", { name: "Pasar a la práctica" })).toBeInTheDocument();
  });

  it("keeps what is written when it cannot be saved", async () => {
    let fails = true;
    const { user, onExit } = await open({
      handlers: {
        learn_save_workshop: () => {
          if (fails) throw { kind: "internal", field: null, message: "No se ha podido guardar." };
          return null;
        },
      },
    });
    await user.click(button("Empezar"));
    await user.click(await screen.findByRole("button", { name: "Saltar el vídeo" }));
    await user.type(await screen.findByLabelText("Apuntes para la próxima sesión"), "Hola");
    await user.click(button("Parar y salir"));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido guardar.");
    expect(onExit).not.toHaveBeenCalled();
    fails = false;
    await user.click(button("Parar y salir"));
    await waitFor(() => expect(onExit).toHaveBeenCalled());
  });
});

describe("Where it is found", () => {
  it("the path stands out the next session, by songs, with its progress", async () => {
    const { user, learn } = learnBackend({}, { music: 5 });
    const onStudy = vi.fn();
    render(<PathScreen state={learn.state.learn} refresh={0} onStudy={onStudy} onOpenTopic={vi.fn()} onOpenLibrary={vi.fn()} />);
    await user.click(await screen.findByRole("button", { name: /^Producción musical/ }));
    expect(button(/^Producción musical/)).toHaveTextContent("5 de 60 sesiones");
    const next = screen.getByRole("region", { name: "Siguiente sesión" });
    expect(within(next).getByRole("heading", { name: "Ritmo de techno" })).toBeInTheDocument();
    expect(within(next).queryByRole("group", { name: "Duración" })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: /^Canción 1.*0 de \d sesiones$/ })).toBeInTheDocument();
    await user.click(within(next).getByRole("button", { name: "Ir a la sesión" }));
    expect(onStudy).toHaveBeenCalledWith({ kind: "workshop", domainId: MUSIC.id, moduleKey: "mp-06" });
  });

  it("today it is an hour, with its reviews apart", async () => {
    const { user } = learnBackend({}, { music: 5, blocks: [block] });
    const { plan } = await api.getStudyToday();
    const onStudy = vi.fn();
    render(<StudyHero plan={plan} block={block} day="Jueves 10" onStudy={onStudy} onChanged={vi.fn()} />);
    expect(screen.getByText("Ritmo de techno, 1 hora de vídeo y práctica")).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "Duración" })).not.toBeInTheDocument();
    await user.click(button("Ir a la sesión"));
    expect(onStudy).toHaveBeenLastCalledWith({ kind: "workshop", domainId: MUSIC.id, blockId: 7 });
    await user.click(button("Repasar 12 min"));
    expect(onStudy).toHaveBeenLastCalledWith({ kind: "session", domainId: MUSIC.id, minutes: 12 });
  });
});
