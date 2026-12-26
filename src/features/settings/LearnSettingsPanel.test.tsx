import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import type { Handlers } from "../../test/learnBackend";
import { LEARN_NEEDS_SETUP, mockLearnState, type LearnOptions } from "../../test/learnFixtures";
import { SettingsScreen } from "./SettingsScreen";

async function setup(o: LearnOptions = {}, handlers: Handlers = {}, part?: string) {
  const learn = mockLearnState(o);
  const backend = mockBackend({ profile: PROFILE }, { ...learn.handlers, ...handlers });
  render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onClose={() => {}} />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Aprender" }));
  if (part) await user.click(within(await screen.findByRole("group", { name: "Apartados de Aprender" })).getByRole("button", { name: part }));
  return { user, learn, backend };
}

describe("Settings of Aprender", () => {
  it("changes the answers of the setup and keeps the rest", async () => {
    const { user, learn } = await setup();
    const form = await screen.findByRole("form", { name: "Aprender" });
    expect(within(form).getByRole("button", { name: "Inglés, preferencia 1" })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(form).getByRole("button", { name: "Inglés, preferencia 1" }));
    await user.click(within(form).getByRole("button", { name: "30 min" }));
    await user.click(within(form).getByRole("button", { name: "Por la mañana" }));
    await user.click(within(form).getByRole("button", { name: "60 min como mucho" }));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(await within(form).findByRole("status")).toHaveTextContent("Cambios guardados.");
    expect(learn.state.learn.settings).toEqual({ domains: ["history", "rhetoric", "humor"], englishLevel: "B1", dailyMinutes: 30, studyDays: [0, 1, 2, 3, 4], sessionMax: 60, timeSlot: "morning" });
  });

  it("does not save without a day", async () => {
    const { user, backend } = await setup();
    const form = await screen.findByRole("form", { name: "Aprender" });
    for (const d of ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes"]) await user.click(within(form).getByRole("button", { name: d }));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(within(form).getAllByRole("alert").map((a) => a.textContent)).toEqual(["Elige al menos un día.", "Revisa lo marcado."]);
    expect(backend.callsTo("learn_save_profile")).toHaveLength(0);
  });

  it("adds a domain of the user, chosen and without a path", async () => {
    const { user, learn } = await setup();
    const form = await screen.findByRole("form", { name: "Tema propio" });
    await user.type(within(form).getByLabelText("Nombre del tema"), "Fotografía");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    expect(await screen.findByRole("button", { name: "Fotografía, preferencia 5" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("button", { name: "Guardar cambios" }));
    expect(await screen.findByText("Cambios guardados.")).toBeInTheDocument();
    expect(learn.state.learn.settings!.domains).toContain("fotografia");
    await user.type(within(form).getByLabelText("Nombre del tema"), "fotografia");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("Ya hay un tema con ese nombre.");
  });

  it("changes the daily limits, only with whole numbers that the engine accepts", async () => {
    const { user, learn } = await setup({}, {}, "Repasos y tarjetas");
    const form = await screen.findByRole("form", { name: "Límites diarios" });
    const reviews = within(form).getByLabelText("Repasos al día, como mucho");
    const before = { ...learn.state.settings };
    const save = async (v: string) => {
      await user.clear(reviews);
      await user.type(reviews, v);
      await user.click(within(form).getByRole("button", { name: "Guardar límites" }));
    };
    await save("dos");
    expect(within(form).getByRole("alert")).toHaveTextContent("Escribe números enteros.");
    await save("5000");
    expect(await within(form).findByRole("alert")).toHaveTextContent("entre 1 y 1000");
    await save("40");
    expect(await within(form).findByRole("status")).toHaveTextContent("Límites guardados.");
    expect(learn.state.settings).toEqual({ ...before, maxReviewsPerDay: 40 });
  });

  it("keeps what was being written while another part is looked at", async () => {
    const { user } = await setup();
    const parts = within(await screen.findByRole("group", { name: "Apartados de Aprender" }));
    await user.type(screen.getByLabelText("Nombre del tema"), "Filosofía");
    await user.click(parts.getByRole("button", { name: "Datos" }));
    expect(screen.getByRole("heading", { name: "Tus datos de Aprender" })).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Tema propio" })).not.toBeInTheDocument();
    await user.click(parts.getByRole("button", { name: "Estudio" }));
    expect(within(screen.getByRole("form", { name: "Tema propio" })).getByRole("textbox")).toHaveValue("Filosofía");
  });

  it("says where to start while Aprender is not set up", async () => {
    await setup({ state: LEARN_NEEDS_SETUP });
    expect(await screen.findByText(/todavía no está configurado/)).toBeInTheDocument();
  });
});

describe("Data of Aprender", () => {
  const button = (name: string | RegExp) => screen.getByRole("button", { name });
  const COPY = "aprender-2026-12-01.db";

  describe("import", () => {
    async function pick(handlers?: Handlers) {
      const b = await setup({}, handlers, "Datos");
      await b.user.click(await screen.findByRole("button", { name: "Elegir un fichero" }));
      return { ...b, preview: await screen.findByRole("group", { name: "Lo que hay en tarjetas.md" }) };
    }

    it("shows the good ones and why the others can't be added, before saving anything", async () => {
      const { user, backend, preview } = await pick();
      expect(preview).toHaveTextContent("tarjetas.md: 2 tarjetas que se pueden añadir y 1 con un problema.");
      expect(within(preview).getByRole("list", { name: "Lo que no se puede añadir" })).toHaveTextContent("línea 14: El tipo «Modismo» no existe");
      expect(backend.callsTo("learn_commit_import")).toHaveLength(0);
      await user.click(button("Añadir 1 tarjeta"));
      expect(await screen.findByText("Una tarjeta añadida.")).toBeInTheDocument();
      expect(backend.callsTo("learn_commit_import")[0]!.args).toEqual({ choice: 1, decisions: [{ index: 0, decision: "create" }, { index: 1, decision: "skip" }] });
    });

    it("one the user already has comes unmarked, and can be marked", async () => {
      const { user, preview } = await pick();
      const twin = within(preview).getByRole("checkbox", { name: /^Do/ });
      expect(twin).not.toBeChecked();
      expect(twin.closest("li")).toHaveTextContent("Ya tienes «do».");
      await user.click(twin);
      await user.click(button("Añadir 2 tarjetas"));
      expect(await screen.findByText("2 tarjetas añadidas.")).toBeInTheDocument();
    });

    it("leaving the preview, or the dialog, saves nothing", async () => {
      const { user, backend } = await pick();
      await user.click(button("Cancelar"));
      expect(screen.queryByRole("group", { name: /^Lo que hay en/ })).not.toBeInTheDocument();
      expect(backend.callsTo("learn_commit_import")).toHaveLength(0);
    });

    it("says why a file can't be read", async () => {
      const { user } = await setup({}, { learn_pick_import: () => { throw { kind: "validation", field: null, message: "El fichero no es de texto." }; } }, "Datos");
      await user.click(await screen.findByRole("button", { name: "Elegir un fichero" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("El fichero no es de texto.");
      expect(button("Elegir un fichero")).toBeEnabled();
    });
  });

  it("exports in the format asked for, and says nothing if the dialog is closed", async () => {
    let name: string | null = "aprender.csv";
    const { user, backend } = await setup({}, { learn_export_data: () => name }, "Datos");
    await user.selectOptions(await screen.findByRole("combobox", { name: "Qué exportar" }), "csv");
    await user.click(button("Exportar"));
    expect(await screen.findByText("Guardado como «aprender.csv».")).toBeInTheDocument();
    expect(backend.callsTo("learn_export_data")[0]!.args).toEqual({ format: "csv" });
    name = null;
    await user.click(button("Exportar"));
    await waitFor(() => expect(screen.queryByText(/^Guardado como/)).not.toBeInTheDocument());
  });

  it("saves a copy, and restores one only with its date in sight and the word written", async () => {
    const { user, backend } = await setup({}, {}, "Datos");
    await user.click(await screen.findByRole("button", { name: "Guardar una copia" }));
    expect(await screen.findByText("Guardado como «aprender-2026-12-10.db».")).toBeInTheDocument();
    await user.click(button("Restaurar una copia"));
    const form = await screen.findByRole("form", { name: `Restaurar «${COPY}»` });
    expect(form).toHaveTextContent(/Es del 1 de diciembre de 2026/);
    const word = within(form).getByRole("textbox", { name: "Escribe RESTAURAR para confirmarlo" });
    expect(word).toHaveFocus();
    await user.type(word, "restaura");
    expect(within(form).getByRole("button", { name: "Restaurar" })).toBeDisabled();
    await user.clear(word);
    await user.type(word, "RESTAURAR{Enter}");
    expect(await screen.findByText(/^Copia restaurada\./)).toBeInTheDocument();
    expect(backend.callsTo("learn_restore_backup").map((c) => c.args)).toEqual([{ choice: 2, word: "RESTAURAR" }]);
  });

  it("says why a copy is no use, and leaves everything as it was", async () => {
    const why = "Esta copia es de una versión más nueva de la app.";
    const { user, backend } = await setup({}, { learn_pick_backup: () => { throw { kind: "validation", field: null, message: why }; } }, "Datos");
    await user.click(await screen.findByRole("button", { name: "Restaurar una copia" }));
    expect(await screen.findByText(why)).toBeInTheDocument();
    expect(backend.callsTo("learn_restore_backup")).toHaveLength(0);
  });

  it("deletes with the words written, keeping a copy that can be brought back from the setup", async () => {
    const { user, learn, backend } = await setup({}, {}, "Datos");
    await user.click(await screen.findByRole("button", { name: "Borrar los datos…" }));
    const form = screen.getByRole("form", { name: "Borrar los datos de Aprender" });
    expect(within(form).getByRole("checkbox", { name: "Guardar antes una copia en la app" })).toBeChecked();
    expect(within(form).getByRole("button", { name: "Borrar todo" })).toBeDisabled();
    await user.type(within(form).getByRole("textbox"), "BORRAR TODO");
    await user.click(within(form).getByRole("button", { name: "Borrar todo" }));
    expect(await screen.findByText(/todavía no está configurado/)).toBeInTheDocument();
    expect(screen.getByText("Los datos de Aprender se han borrado.")).toBeInTheDocument();
    expect(backend.callsTo("learn_delete_data")[0]!.args).toEqual({ words: "BORRAR TODO", keepCopy: true });
    expect(learn.state.learn.status).toBe("needs_setup");
    await user.click(await screen.findByText("Copias que ha hecho la app (1)"));
    await user.click(button(/^Restaurar la del 10 de diciembre de 2026/));
    expect(await screen.findByRole("form", { name: "Restaurar «antes-de-borrar.db»" })).toBeInTheDocument();
  });

  it("without a copy it warns that nothing can be brought back", async () => {
    const { user, backend } = await setup({}, {}, "Datos");
    await user.click(await screen.findByRole("button", { name: "Borrar los datos…" }));
    await user.click(screen.getByRole("checkbox", { name: "Guardar antes una copia en la app" }));
    expect(screen.getByText(/También se borrarán las copias de Aprender .* Ajustes, Copias/)).toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Escribe BORRAR TODO para confirmarlo" }), "BORRAR TODO{Enter}");
    await waitFor(() => expect(backend.callsTo("learn_delete_data")[0]?.args).toEqual({ words: "BORRAR TODO", keepCopy: false }));
    expect(screen.queryByText(/^Copias que ha hecho la app/)).not.toBeInTheDocument();
  });
});
