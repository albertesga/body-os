import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SaveCardInput } from "../../../ipc/bindings/learn/SaveCardInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { CardForm } from "../CardForm";
import { LibraryScreen } from "../LibraryScreen";
import { CardTypes } from "./CardTypes";
import { OrganizeLayer } from "./OrganizeLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const topic = (name: string) => TOOLS.organization.topics.find((t) => t.name === name)!;
const optionsOf = (select: HTMLElement) => within(select).getAllByRole("option").map((o) => o.textContent!.trim());

async function open(handlers?: Handlers) {
  const b = learnBackend(handlers);
  render(<OrganizeLayer state={LEARN_READY} onClose={vi.fn()} />);
  await screen.findByRole("heading", { name: "Temas" });
  return b;
}

describe("Order of the cards", () => {
  it("creates a topic inside another", async () => {
    const { user, tools } = await open();
    await user.click(button("Nuevo tema"));
    const form = screen.getByRole("form", { name: "Nuevo tema" });
    expect(within(form).getByRole("textbox", { name: "Nombre" })).toHaveFocus();
    await user.keyboard("Phrasal verbs");
    await user.selectOptions(within(form).getByRole("combobox", { name: "Dentro de" }), String(topic("02 · Verbos base").id));
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("button", { name: "Cambiar Ruta de inicio · Inglés › 02 · Verbos base › Phrasal verbs" })).toBeInTheDocument();
    expect(tools.organization.topics.at(-1)).toMatchObject({ name: "Phrasal verbs", parentId: topic("02 · Verbos base").id });
  });

  it("changes what a topic is about", async () => {
    const { user, tools } = await open();
    const name = "Cambiar Ruta de inicio · Inglés › 02 · Verbos base";
    await user.click(button(name));
    const about = screen.getByRole("combobox", { name: "De qué" });
    expect(about).toHaveDisplayValue("Inglés");
    await user.selectOptions(about, "Historia");
    await user.click(button("Guardar"));
    await user.click(await screen.findByRole("button", { name }));
    expect(screen.getByRole("combobox", { name: "De qué" })).toHaveDisplayValue("Historia");
    expect(tools.organization.topics.find((t) => t.id === topic("02 · Verbos base").id)!.domainId).toBe("history");
  });

  it("does not offer to put a topic inside itself or inside what it holds", async () => {
    const { user } = await open();
    await user.click(button("Cambiar Ruta de inicio · Historia › 02 · Grecia antigua"));
    const places = optionsOf(screen.getByRole("combobox", { name: "Dentro de" }));
    expect(places).toContain("01 · Prehistoria y primeras civilizaciones");
    expect(places).not.toContain("02 · Grecia antigua");
    expect(places).not.toContain("Atenas clásica y sus guerras");
  });

  it("says why it is not saved and keeps what was written", async () => {
    const said = "No puedes mover un tema dentro de sí mismo";
    const { user } = await open({ learn_save_group: () => { throw { kind: "validation", field: "parentId", message: said }; } });
    await user.click(button("Nueva colección"));
    await user.keyboard("Viaje a Roma");
    await user.click(button("Guardar"));
    expect(await screen.findByRole("alert")).toHaveTextContent(said);
    expect(screen.getByRole("textbox", { name: "Nombre" })).toHaveValue("Viaje a Roma");
  });

  it("archives a collection, tells it apart and gets it back", async () => {
    const { user, tools } = await open();
    await user.click(button("Archivar Para la charla"));
    await user.click(await screen.findByText("Archivados (1)"));
    expect(tools.organization.collections[0]!.archived).toBe(true);
    await user.click(button("Recuperar Para la charla"));
    await waitFor(() => expect(tools.organization.collections[0]!.archived).toBe(false));
  });

  it("joins two tags when one takes the name of the other", async () => {
    const { user } = await open();
    const count = (name: string) => TOOLS.organization.tags.find((t) => t.name === name)!.itemCount;
    await user.click(button("Cambiar la etiqueta heurística práctica"));
    const name = screen.getByRole("textbox", { name: "Nombre de la etiqueta" });
    await user.clear(name);
    await user.type(name, "convención práctica{Enter}");
    const joined = `${count("heurística práctica") + count("convención práctica")} tarjetas`;
    await waitFor(() => expect(button("Cambiar la etiqueta convención práctica").closest("li")).toHaveTextContent(joined));
    expect(screen.queryByRole("button", { name: "Cambiar la etiqueta heurística práctica" })).not.toBeInTheDocument();
  });
});

describe("Finding by topic, collection or tag", () => {
  it("asks for the ones of a topic with all it holds, of a collection or of a tag", async () => {
    const { user, backend } = learnBackend();
    const onOpen = vi.fn();
    render(<LibraryScreen state={LEARN_READY} refresh={0} onOpen={onOpen} />);
    const where = await screen.findByRole("combobox", { name: "Tema, colección o etiqueta" });
    const asked = () => backend.callsTo("learn_search_cards").at(-1)!.args.query;
    await user.selectOptions(where, `topic:${topic("02 · Grecia antigua").id}`);
    await waitFor(() => expect(asked()).toMatchObject({ topicId: topic("02 · Grecia antigua").id, collectionId: null, tags: [] }));
    await user.selectOptions(where, "Para la charla");
    await waitFor(() => expect(asked()).toMatchObject({ topicId: null, collectionId: TOOLS.organization.collections[0]!.id }));
    await user.selectOptions(where, "humor");
    await waitFor(() => expect(asked()).toMatchObject({ collectionId: null, tags: ["humor"] }));
    await user.click(button("Ordenar en temas y colecciones"));
    expect(onOpen).toHaveBeenCalledWith({ kind: "organize" });
  });

  it("of one theme, it only offers its topics", async () => {
    const { user } = learnBackend();
    render(<LibraryScreen state={LEARN_READY} refresh={0} onOpen={vi.fn()} />);
    const where = await screen.findByRole("combobox", { name: "Tema, colección o etiqueta" });
    await user.click(button("Humor"));
    expect(optionsOf(where)).toContain("Juegos de palabras");
    expect(optionsOf(where)).not.toContain("02 · Grecia antigua");
  });
});

describe("Own kinds of card", () => {
  it("creates one with its fields and offers it when making a card", async () => {
    const { user, backend } = learnBackend();
    const settings = render(<CardTypes state={LEARN_READY} />);
    await user.click(await screen.findByRole("button", { name: "Nuevo tipo de tarjeta" }));
    await user.keyboard("Receta de discurso");
    await user.selectOptions(screen.getByRole("combobox", { name: "Para" }), "Retórica");
    await user.type(screen.getByRole("textbox", { name: "Nombre del campo 1" }), "Gancho");
    await user.click(button("Añadir un campo"));
    await user.type(screen.getByRole("textbox", { name: "Nombre del campo 2" }), "Cierre");
    await user.selectOptions(screen.getByRole("combobox", { name: "Qué guarda el campo 2" }), "Una opción entre varias");
    await user.type(screen.getByRole("textbox", { name: "Opciones del campo 2" }), "Una pregunta{Enter}Un silencio{Enter}");
    await user.click(button("Guardar el tipo"));
    expect((await screen.findByText("Receta de discurso")).closest("li")).toHaveTextContent("Retórica: Gancho, Cierre");
    expect(backend.callsTo("learn_save_card_type")[0]!.args.input).toEqual({
      domainId: "rhetoric",
      label: "Receta de discurso",
      fields: [
        { key: "", label: "Gancho", kind: "long_text" },
        { key: "", label: "Cierre", kind: "choice", options: ["Una pregunta", "Un silencio"] },
      ],
    });
    settings.unmount();

    render(<CardForm state={LEARN_READY} onClose={vi.fn()} onSaved={vi.fn()} />);
    await user.selectOptions(await screen.findByRole("combobox", { name: "Tema" }), "Retórica");
    await user.selectOptions(screen.getByRole("combobox", { name: "Tipo" }), "Receta de discurso");
    await user.type(screen.getByRole("textbox", { name: "Título" }), "Abrir con una cifra");
    await user.click(screen.getByText("Más detalles"));
    await user.type(screen.getByRole("textbox", { name: "Gancho" }), "Una que sorprenda");
    await user.selectOptions(screen.getByRole("combobox", { name: "Cierre" }), "Un silencio");
    await user.click(button("Guardar"));
    await waitFor(() => expect(backend.callsTo("learn_save_card")).toHaveLength(1));
    const { content } = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    expect(Object.values(content.typeFields)).toEqual(["Una que sorprenda", "Un silencio"]);
  });

  it("retires a field with data instead of deleting it, and can bring it back", async () => {
    const own = { id: 900, key: "own", domainId: null, label: "Receta de discurso", isBuiltin: false, archived: false, fields: [{ key: "gancho", label: "Gancho", kind: "text" as const }, { key: "cierre", label: "Cierre", kind: "text" as const }] };
    const { user, backend } = learnBackend({ learn_list_card_types: () => [own] });
    render(<CardTypes state={LEARN_READY} />);
    await user.click(await screen.findByRole("button", { name: "Cambiar Receta de discurso" }));
    expect(screen.getByRole("combobox", { name: "Qué guarda el campo 2" })).toBeDisabled();
    await user.click(button("Quitar el campo Cierre"));
    expect(screen.getByText(/Las tarjetas que lo tenían lo conservan/)).toBeInTheDocument();
    expect(button("Recuperar el campo Cierre")).toBeInTheDocument();
    await user.click(button("Guardar el tipo"));
    await waitFor(() => expect(backend.callsTo("learn_save_card_type")).toHaveLength(1));
    expect(backend.callsTo("learn_save_card_type")[0]!.args).toMatchObject({ id: 900, input: { fields: [{ key: "gancho" }, { key: "cierre", archived: true }] } });
  });
});
