import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { FullCopies } from "../../ipc/bindings/FullCopies";
import { CHOICE, COPIES, copiesHandlers } from "../../test/copiesFixtures";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { todayIso } from "../../shared/dates";
import { SettingsScreen } from "../settings/SettingsScreen";

async function setup(info: FullCopies = COPIES, handlers: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const backend = mockBackend({ profile: PROFILE }, { ...copiesHandlers(info), ...handlers });
  const onRestored = vi.fn();
  render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={onRestored} onClose={() => {}} />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Copias" }));
  await screen.findByRole("heading", { name: "Guardar una copia de todo" });
  return { user, backend, onRestored };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const confirm = () => screen.getByRole("form", { name: /^Restaurar «/ });
const failure = (message: string) => () => {
  throw { kind: "validation", field: "file", message };
};

describe("Saving a copy of everything", () => {
  it("saves it with the photos and videos, and says where the data go", async () => {
    const { user, backend } = await setup();
    expect(screen.getByText(/va sin cifrar/)).toHaveTextContent("datos de salud");
    const media = screen.getByRole("checkbox", { name: "Incluir las fotos y los vídeos de tus intentos (12, 398 MB)" });
    expect(media).toBeChecked();
    await user.click(button("Guardar una copia"));
    expect(await screen.findByText(`Guardado como «plan-os-${todayIso()}.planosbackup».`)).toBeInTheDocument();
    expect(backend.callsTo("save_full_copy")[0]!.args).toEqual({ media: true, today: todayIso() });
    await user.click(media);
    await user.click(button("Guardar una copia"));
    await waitFor(() => expect(backend.callsTo("save_full_copy")[1]!.args).toMatchObject({ media: false }));
  });

  it("does not ask about photos when there are none, and says nothing if the dialog is closed", async () => {
    const { user, backend } = await setup({ ...COPIES, media: { files: 0, bytes: 0 } }, { save_full_copy: () => null });
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
    await user.click(button("Guardar una copia"));
    await waitFor(() => expect(backend.callsTo("save_full_copy")[0]!.args).toMatchObject({ media: false }));
    expect(screen.queryByText(/Guardado como/)).not.toBeInTheDocument();
  });

  it("says what is not in it", async () => {
    const { user } = await setup({ ...COPIES, closed: ["food"] });
    expect(screen.getByText("Ahora no se puede abrir Comida, así que no irá en la copia.")).toBeInTheDocument();
    await user.click(button("Guardar una copia"));
    expect(await screen.findByText("No lleva Comida: sus datos no se han podido leer.")).toBeInTheDocument();
  });

  it("explains why it was not saved", async () => {
    const { user } = await setup(COPIES, { save_full_copy: failure("No se ha podido escribir en el disco.") });
    await user.click(button("Guardar una copia"));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido escribir en el disco.");
  });
});

describe("Going back to a copy", () => {
  it("shows what it has and changes nothing without the word", async () => {
    const { user, backend, onRestored } = await setup();
    await user.click(button("Elegir una copia"));
    await waitFor(() => expect(confirm()).toHaveTextContent("8 de diciembre de 2026"));
    expect(confirm()).toHaveTextContent("lleva Cuerpo y la Semana, Comida, Aprender y 12 fotos y vídeos de tus intentos (398 MB)");
    expect(confirm()).toHaveTextContent("Antes se guarda una copia de lo que hay");
    const go = within(confirm()).getByRole("button", { name: "Restaurar" });
    const word = within(confirm()).getByLabelText("Escribe RESTAURAR para confirmarlo");
    await user.type(word, "restaurar");
    expect(go).toBeDisabled();
    await user.clear(word);
    await user.type(word, "RESTAURAR");
    await user.click(go);
    await waitFor(() => expect(onRestored).toHaveBeenCalledTimes(1));
    expect(backend.callsTo("restore_full_copy").map((c) => c.args)).toEqual([{ choice: CHOICE.choice, word: "RESTAURAR" }]);
  });

  it("says which part is missing and stays as it is", async () => {
    const { user, onRestored } = await setup(COPIES, { pick_full_copy: () => ({ ...CHOICE, parts: ["body", "learn"], media: { files: 0, bytes: 0 } }) });
    await user.click(button("Elegir una copia"));
    await waitFor(() => expect(confirm()).toHaveTextContent("lleva Cuerpo y la Semana y Aprender. No lleva Comida: se queda como está. No lleva fotos ni vídeos."));
    await user.click(button("Cancelar"));
    expect(button("Elegir una copia")).toBeInTheDocument();
    expect(onRestored).not.toHaveBeenCalled();
  });

  it("lists the ones the app made, with their reason and their size", async () => {
    const { user, backend } = await setup();
    const rows = within(screen.getByRole("list", { name: "Copias que ha guardado la app" })).getAllByRole("listitem");
    expect(rows.map((r) => r.textContent)).toEqual([expect.stringMatching(/^7 de diciembre de 2026.*Antes de restaurar otra · 412 MB/), expect.stringMatching(/^1 de diciembre de 2026.*Antes de actualizar Plan OS · 9,4 MB/)]);
    await user.click(within(rows[1]!).getByRole("button", { name: /^Restaurar/ }));
    await waitFor(() => expect(confirm()).toBeInTheDocument());
    expect(backend.callsTo("open_full_copy")[0]!.args).toEqual({ name: COPIES.copies[1]!.name });
  });

  it("deletes one of the app only after asking", async () => {
    const { user, backend } = await setup();
    const rows = () => within(screen.getByRole("list", { name: "Copias que ha guardado la app" })).getAllByRole("listitem");
    await user.click(within(rows()[0]!).getByRole("button", { name: /^Borrar/ }));
    expect(rows()[0]).toHaveTextContent("¿Borrarla? No se podrá recuperar.");
    await user.click(button("No"));
    expect(backend.callsTo("delete_full_copy")).toHaveLength(0);
    await user.click(within(rows()[0]!).getByRole("button", { name: /^Borrar/ }));
    await user.click(button(/^Sí, borrar/));
    await waitFor(() => expect(rows()).toHaveLength(1));
    expect(rows()[0]).toHaveTextContent("Antes de actualizar Plan OS");
    expect(backend.callsTo("delete_full_copy")[0]!.args).toEqual({ name: COPIES.copies[0]!.name });
  });

  it("lets nothing else be used while it is restored", async () => {
    let finish = () => {};
    const { user, onRestored } = await setup(COPIES, {
      restore_full_copy: () =>
        new Promise((resolve) => {
          finish = () => resolve({ restarting: false });
        }),
    });
    await user.click(button("Elegir una copia"));
    await user.type(await screen.findByLabelText("Escribe RESTAURAR para confirmarlo"), "RESTAURAR{Enter}");
    const cover = await screen.findByRole("alertdialog", { name: "Restaurando la copia" });
    expect(cover).toHaveTextContent("No cierres Plan OS");
    expect(cover).toHaveFocus();
    await user.tab();
    expect(cover).toHaveFocus();
    finish();
    await waitFor(() => expect(onRestored).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("explains why a copy is not good, or why it was not restored", async () => {
    const { user, onRestored } = await setup(COPIES, { open_full_copy: failure("La copia está dañada o la ha cambiado otro programa."), restore_full_copy: failure("No se ha podido restaurar la copia. Todo sigue como estaba.") });
    await user.click(screen.getAllByRole("button", { name: /^Restaurar la del/ })[0]!);
    expect(await screen.findByRole("alert")).toHaveTextContent("La copia está dañada");
    await user.click(button("Elegir una copia"));
    await user.type(await screen.findByLabelText("Escribe RESTAURAR para confirmarlo"), "RESTAURAR");
    await user.click(within(confirm()).getByRole("button", { name: "Restaurar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Todo sigue como estaba");
    expect(onRestored).not.toHaveBeenCalled();
  });
});
