import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CaptureInput } from "../../../ipc/bindings/learn/CaptureInput";
import type { SaveCardInput } from "../../../ipc/bindings/learn/SaveCardInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_NEEDS_SETUP, LEARN_READY } from "../../../test/learnFixtures";
import { InboxTab } from "./InboxTab";
import { JotLayer } from "./JotLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });

describe("Jotting down", () => {
  const open = (handlers?: Handlers) => {
    const b = learnBackend(handlers);
    const onSaved = vi.fn();
    render(<JotLayer onSaved={onSaved} onClose={vi.fn()} />);
    return { ...b, onSaved };
  };

  it("needs only a text, and Ctrl+Enter saves it", async () => {
    const { user, backend, onSaved } = open();
    const text = await screen.findByLabelText("Qué quieres recordar");
    expect(text).toHaveFocus();
    await user.type(text, "to cut corners");
    await user.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(backend.callsTo("learn_save_capture")[0]!.args).toEqual({
      id: null,
      input: { kind: "text", content: "to cut corners", title: "", domainId: null, sourceId: null, sourceNote: "", url: "", timestamp: null, notes: "", examples: [] },
    });
  });

  it("empty, it says so and saves nothing", async () => {
    const { user, onSaved, tools } = open();
    const before = tools.notes.length;
    await user.click(await screen.findByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe qué quieres apuntar");
    expect(onSaved).not.toHaveBeenCalled();
    expect(tools.notes).toHaveLength(before);
  });

  it("keeps the rest folded: theme, source, minute and examples", async () => {
    const { user, backend, onSaved } = open();
    await user.type(await screen.findByLabelText("Qué quieres recordar"), "La imprenta");
    await user.click(screen.getByText("Más detalles"));
    await user.selectOptions(screen.getByLabelText("Tema"), "Historia");
    await user.selectOptions(await screen.findByLabelText("De una fuente tuya"), "The history of English");
    await user.type(screen.getByLabelText("Minuto, si es un vídeo"), "2:30");
    await user.type(screen.getByLabelText("Ejemplos"), "Uno{Enter}{Enter}Dos");
    await user.click(button("Guardar"));
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    const input = backend.callsTo("learn_save_capture")[0]!.args.input as CaptureInput;
    expect(input).toMatchObject({ domainId: "history", sourceId: 36, timestamp: "2:30", examples: ["Uno", "Dos"] });
  });

  it("before choosing what to study, it says where to start", async () => {
    open({ learn_get_state: () => LEARN_NEEDS_SETUP });
    expect(await screen.findByText("Primero elige qué quieres estudiar, en Camino.")).toBeInTheDocument();
  });
});

describe("Inbox", () => {
  const open = async (handlers?: Handlers) => {
    const b = learnBackend(handlers);
    const on = { onJot: vi.fn(), onOpenCard: vi.fn(), onOpenSource: vi.fn(), onChanged: vi.fn() };
    render(<InboxTab state={LEARN_READY} refresh={0} {...on} />);
    await waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
    return { ...b, ...on };
  };
  const row = (name: string) => screen.getByText(name).closest("li")!;

  it("empty, it explains what it is for", async () => {
    const { user, onJot } = await open({ learn_list_captures: () => ({ items: [], counts: { pending: 0, postponed: 0, processed: 0, archived: 0 }, repeated: [] }) });
    expect(screen.getByRole("heading", { name: "Aquí llega lo que apuntes" })).toBeInTheDocument();
    await user.click(button("Apuntar algo"));
    expect(onJot).toHaveBeenCalled();
  });

  it("makes a card with what the note already says, and the note leaves", async () => {
    const { user, backend, onOpenCard, onChanged } = await open();
    await user.click(within(row("to cut corners")).getByRole("button", { name: "Crear tarjeta" }));
    const form = await screen.findByRole("dialog", { name: "Nueva tarjeta" });
    expect(await within(form).findByLabelText("En inglés")).toHaveValue("to cut corners");
    await user.type(within(form).getByLabelText("Qué significa"), "hacer una chapuza");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    const made = await screen.findByText(/«to cut corners» ya es una tarjeta/);
    const input = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    expect(input.origin).toEqual({ from: "capture", id: 1 });
    expect(input.content.domainId).toBe("english");
    expect(screen.queryByText("Palabra o expresión", { exact: false })).not.toBeInTheDocument();
    expect(button("Ordenados (2)")).toBeInTheDocument();
    expect(onChanged).toHaveBeenCalled();
    await user.click(within(made).getByRole("button", { name: "Ver la tarjeta" }));
    expect(onOpenCard).toHaveBeenCalledWith(expect.any(Number));
  });

  it("closing the form of the card leaves the note where it was", async () => {
    const { user, backend } = await open();
    await user.click(within(row("to cut corners")).getByRole("button", { name: "Crear tarjeta" }));
    await screen.findByLabelText("Qué significa");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(row("to cut corners")).toBeInTheDocument();
    expect(backend.callsTo("learn_save_card")).toHaveLength(0);
  });

  it("leaves a note for within a week, and brings it back before", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 10, 13, 20) });
    try {
      const { user, backend } = await open();
      await user.click(within(row("to cut corners")).getByRole("button", { name: "Más tarde" }));
      await user.click(button("En una semana"));
      await waitFor(() => expect(screen.queryByText("to cut corners")).not.toBeInTheDocument());
      expect(backend.callsTo("learn_move_capture")[0]!.args).toEqual({ id: 1, change: { to: "later", until: "2026-12-17" } });
      await user.click(button("Más tarde (2)"));
      expect(await screen.findByText(/^Palabra o expresión, vuelve en 7 días$/)).toBeInTheDocument();
      await user.click(within(row("to cut corners")).getByRole("button", { name: "Traer ahora" }));
      await waitFor(() => expect(screen.queryByText("to cut corners")).not.toBeInTheDocument());
      await user.click(button(/^Pendientes/));
      expect(await screen.findByText("to cut corners")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("notices two notes with the same link and joins them", async () => {
    const { user, backend } = await open();
    expect(screen.getByText(/«La caída de Roma» y «Artículo sobre Roma» parecen el mismo apunte\./)).toBeInTheDocument();
    await user.click(button("Juntarlos"));
    await waitFor(() => expect(screen.queryByText("Artículo sobre Roma")).not.toBeInTheDocument());
    expect(backend.callsTo("learn_merge_captures")[0]!.args).toEqual({ id: 2, otherIds: [3] });
    expect(screen.getByText("La caída de Roma")).toBeInTheDocument();
    expect(screen.queryByText(/parecen el mismo apunte/)).not.toBeInTheDocument();
  });

  it("opens a note, edits it and keeps it as a source", async () => {
    const { user, tools, onOpenSource } = await open();
    await user.click(screen.getByText("La caída de Roma"));
    const sheet = await screen.findByRole("dialog", { name: "Apunte" });
    await user.click(await within(sheet).findByRole("button", { name: "Editar" }));
    const notes = await screen.findByLabelText("Notas");
    await user.type(notes, "Para la charla");
    await user.click(within(screen.getByRole("dialog", { name: "Editar apunte" })).getByRole("button", { name: "Guardar" }));
    expect(await within(sheet).findByText("Para la charla")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Guardar como fuente" }));
    await user.click(await within(sheet).findByRole("button", { name: "Ver la fuente" }));
    expect(onOpenSource).toHaveBeenCalledWith(tools.sheets.at(-1)!.detail.source.id);
    expect(tools.sheets.at(-1)!.detail.source).toMatchObject({ title: "La caída de Roma", url: "https://example.org/roma" });
  });

  it("deletes a note only after asking", async () => {
    const { user, backend } = await open();
    await user.click(screen.getByText("to cut corners"));
    await user.click(await screen.findByRole("button", { name: "Borrar" }));
    expect(backend.callsTo("learn_delete_capture")).toHaveLength(0);
    await user.click(button("Borrar el apunte"));
    await waitFor(() => expect(screen.queryByText("to cut corners")).not.toBeInTheDocument());
    expect(backend.callsTo("learn_delete_capture")[0]!.args).toEqual({ id: 1 });
  });

  it("a note a card came from can be archived, not deleted", async () => {
    const { user, onOpenCard } = await open();
    await user.click(button("Ordenados (1)"));
    await user.click(await screen.findByText("La historia no se repite, pero rima"));
    const sheet = await screen.findByRole("dialog", { name: "Apunte" });
    await user.click(await within(sheet).findByRole("button", { name: /^La historia rima/ }));
    expect(onOpenCard).toHaveBeenCalled();
    expect(within(sheet).queryByRole("button", { name: "Borrar" })).not.toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Archivar" }));
    expect(await screen.findByRole("button", { name: "Archivados (2)" })).toBeInTheDocument();
  });
});
