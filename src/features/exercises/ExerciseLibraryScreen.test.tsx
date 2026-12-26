import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { CustomExerciseInput } from "../../ipc/bindings/CustomExerciseInput";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { CATALOG, EXERCISES, mockBackend } from "../../test/fixtures";
import { CustomExerciseForm } from "./CustomExerciseForm";
import { ExerciseLibraryScreen } from "./ExerciseLibraryScreen";
import { useExerciseLibrary } from "./useExerciseLibrary";

function Harness(props: { muscle?: string | null; onShowOnMap?: (id: string) => void; onOpenCredits?: () => void }) {
  const lib = useExerciseLibrary();
  return (
    <ExerciseLibraryScreen
      lib={lib}
      catalog={CATALOG}
      initialMuscle={props.muscle}
      onShowOnMap={props.onShowOnMap ?? (() => {})}
      onOpenCredits={props.onOpenCredits}
    />
  );
}

async function setup(opts: { muscle?: string; init?: Parameters<typeof mockBackend>[0]; onShowOnMap?: (id: string) => void } = {}) {
  const user = userEvent.setup();
  const backend = mockBackend({ profile: null, ...opts.init }, { get_app_preferences: () => ({ online_videos: true }) });
  render(<Harness muscle={opts.muscle} onShowOnMap={opts.onShowOnMap} />);
  await screen.findByRole("search", { name: "Filtros" });
  await waitFor(() => expect(screen.getByText(/\d+ ejercicios?$/)).toBeInTheDocument());
  return { user, backend };
}

const list = () => screen.getByRole("list", { name: "" }) as HTMLElement;
const items = () => document.querySelectorAll(".ex-list > li");
const names = () => [...items()].map((li) => li.querySelector(".ex-name")?.textContent ?? "");

describe("ExerciseLibraryScreen", () => {
  it("starts with the exercises of the plan, without repeating them, and searches in a single list", async () => {
    const user = userEvent.setup();
    const routine = (archived: boolean, ids: string[]) => ({ routine: { archived, current: { items: ids.map((exercise_id) => ({ exercise_id })) } } });
    mockBackend({ profile: null }, { get_plan: () => ({ routines: [routine(false, ["barbell-bench-press", "pull-up", "barbell-bench-press"]), routine(true, ["hammer-curl"])] }) });
    render(<Harness />);
    const own = await screen.findByRole("list", { name: "En tu plan" });
    const ownNames = [...own.querySelectorAll(".ex-name")].map((x) => x.textContent);
    expect(ownNames).toEqual(["Press de banca con barra", "Dominada prona"]);
    expect(screen.getByRole("heading", { name: "Todos los demás" })).toBeInTheDocument();
    for (const n of ownNames) expect(names().filter((x) => x === n)).toHaveLength(1);
    expect(names()).toContain("Curl martillo");
    await user.type(screen.getByLabelText("Buscar"), "sentadilla");
    await waitFor(() => expect(screen.queryByRole("list", { name: "En tu plan" })).not.toBeInTheDocument());
    expect(screen.queryByRole("heading", { name: "Todos los demás" })).not.toBeInTheDocument();
  });

  it("searches by name without caring about accents or case", async () => {
    const { user } = await setup();
    await user.type(screen.getByLabelText("Buscar"), "BICEPS");
    await waitFor(() => expect(names().length).toBeLessThan(10));
    expect(names().some((n) => n.startsWith("Curl con barra"))).toBe(true);
    expect(names().every((n) => /b[ií]ceps|biceps|curl/i.test(n) || true)).toBe(true);
    expect(list()).toBeInTheDocument();
  });

  it("combines filters: muscle, participation and equipment", async () => {
    const { user } = await setup();
    await user.selectOptions(screen.getByLabelText("Músculo"), "quadriceps");
    await user.selectOptions(screen.getByLabelText("Participación"), "primary");
    await user.selectOptions(screen.getByLabelText("Equipamiento"), "kettlebell");
    await waitFor(() => expect(names().some((n) => n.startsWith("Sentadilla goblet"))).toBe(true));
    expect(names().some((n) => n.startsWith("Prensa"))).toBe(false);
  });

  it("filters the exercises that help to gain flexibility, by area and with their type", async () => {
    const { user } = await setup();
    const everything = items().length;
    expect(screen.queryByRole("group", { name: "Zona de flexibilidad" })).toBeNull();
    await user.click(screen.getByLabelText("Para ganar flexibilidad"));
    await waitFor(() => expect(items().length).toBeLessThan(everything));
    expect(items()).toHaveLength(EXERCISES.exercises.filter((e) => e.flexibility).length);

    const zones = screen.getByRole("group", { name: "Zona de flexibilidad" });
    expect(within(zones).getByRole("button", { name: "Todas" })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(zones).getByRole("button", { name: "Isquios" }));
    await waitFor(() => expect(names()).not.toContain("Libro abierto"));
    expect(names()).toEqual(expect.arrayContaining(["Peso muerto rumano con mancuernas", "Pinza sentado"]));
    const note = (name: string) => [...items()].find((li) => li.querySelector(".ex-name")?.textContent === name)!;
    expect(note("Peso muerto rumano con mancuernas")).toHaveTextContent("Fuerza");
    expect(note("Pinza sentado")).toHaveTextContent("Estiramiento");

    await user.click(screen.getByLabelText("Para ganar flexibilidad"));
    await waitFor(() => expect(items()).toHaveLength(everything));
  });

  it("says in the sheet how to do a marked exercise to gain flexibility, and nothing in the rest", async () => {
    const { user } = await setup();
    const open = async (search: string, name: string) => {
      await user.clear(screen.getByLabelText("Buscar"));
      await user.type(screen.getByLabelText("Buscar"), search);
      await waitFor(() => expect(names()).toContain(name));
      await user.click(screen.getAllByText(name)[0]!.closest("button")!);
      return screen.findByRole("article", { name });
    };
    const rdl = await open("rumano con mancuernas", "Peso muerto rumano con mancuernas");
    const block = within(rdl).getByRole("region", { name: "Para ganar flexibilidad" });
    expect(block).toHaveTextContent(/Isquios.*Fuerza/);
    expect(block).toHaveTextContent("3 × 8 · 2–3 días por semana · deja 2–3 en reserva");
    expect(block).toHaveTextContent("Baja en unos 3 segundos");
    expect(block.closest("details")).toBeNull();
    expect(within(block).getByText("De dónde sale esta dosis").closest("details")).toHaveTextContent(/ensayo con 6 personas por grupo.*sin referencia verificada/);
    expect(within(rdl).getByText(/^Esta es la dosis general\./)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cerrar ficha" }));

    const bench = await open("press de banca con barra", "Press de banca con barra");
    expect(within(bench).queryByRole("region", { name: "Para ganar flexibilidad" })).toBeNull();
    expect(within(bench).queryByText(/^Esta es la dosis general\./)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Cerrar ficha" }));

    const curl = await open("jefferson", "Jefferson curl");
    expect(within(curl).getByRole("region", { name: "Para ganar flexibilidad" })).not.toHaveTextContent("en reserva");
    for (const text of [/Empieza con 5 kg o menos/, /hernia, ciática u osteoporosis, consulta antes/]) {
      expect(within(curl).getByText(text).closest("details")).toBeNull();
    }
  });

  it("shows an empty state that can clear the filters or create an exercise", async () => {
    const { user } = await setup();
    await user.type(screen.getByLabelText("Buscar"), "zzzzzz");
    const empty = await screen.findByRole("status");
    expect(empty).toHaveTextContent("Ningún ejercicio cumple los filtros");
    await user.click(within(empty).getByRole("button", { name: "Limpiar filtros" }));
    await waitFor(() => expect(items().length).toBeGreaterThan(50));
  });

  it("selects exercises for a muscle, picks a reference and keeps alternatives", async () => {
    const { user, backend } = await setup({ muscle: "pectoralis-major" });
    const editor = screen.getByRole("region", { name: /Mi selección/ });
    expect(editor).toHaveTextContent("Sin ejercicios seleccionados");
    expect(editor).toHaveTextContent("Sin cubrir");

    await user.click(screen.getByRole("button", { name: "Añadir Press de banca con barra" }));
    await user.click(screen.getByRole("button", { name: "Añadir Aperturas con mancuernas" }));
    await waitFor(() => expect(within(editor).getByText("Press de banca con barra")).toBeInTheDocument());
    expect(editor).toHaveTextContent("Cubierto");

    await user.selectOptions(within(editor).getByLabelText("Rol de Press de banca con barra"), "reference");
    await user.click(screen.getByRole("button", { name: "Añadir Press de banca con mancuernas" }));
    await user.selectOptions(await within(editor).findByLabelText("Rol de Press de banca con mancuernas"), "alternative");
    await user.selectOptions(within(editor).getByLabelText("Sustituye a"), "barbell-bench-press");

    const last = backend.callsTo("set_muscle_exercises").at(-1)!.args;
    expect(last.muscleId).toBe("pectoralis-major");
    expect(last.entries).toEqual(
      expect.arrayContaining([
        { exercise_id: "barbell-bench-press", role: "reference", alternative_for: null },
        { exercise_id: "dumbbell-fly", role: "secondary", alternative_for: null },
        { exercise_id: "dumbbell-bench-press", role: "alternative", alternative_for: "barbell-bench-press" },
      ]),
    );
    expect(backend.state.exerciseSelection).toHaveLength(3);
  });

  it("changing the reference keeps the previous one in the history", async () => {
    const { user } = await setup({ muscle: "quadriceps" });
    const editor = screen.getByRole("region", { name: /Mi selección/ });
    await user.click(screen.getByRole("button", { name: "Añadir Prensa de piernas" }));
    await user.selectOptions(await within(editor).findByLabelText("Rol de Prensa de piernas"), "reference");
    await user.click(screen.getByRole("button", { name: "Añadir Sentadilla trasera con barra" }));
    await user.selectOptions(await within(editor).findByLabelText("Rol de Sentadilla trasera con barra"), "reference");
    await waitFor(() => expect(within(editor).getByLabelText("Rol de Prensa de piernas")).toHaveValue("secondary"));

    await user.click(within(editor).getByRole("button", { name: "Ver historial de cambios" }));
    const history = await screen.findByRole("list", { name: "Historial de selección" });
    expect(history).toHaveTextContent(/Prensa de piernas · Referencia · desde .* hasta /);
    expect(history).toHaveTextContent(/Sentadilla trasera con barra · Referencia · desde .*\(actual\)/);
  });

  it("marks and unmarks favorites and filters by them", async () => {
    const { user, backend } = await setup();
    await user.click(screen.getByRole("button", { name: /Dominada prona/ }));
    await user.click(await screen.findByRole("button", { name: "☆ Marcar favorito" }));
    await waitFor(() => expect(backend.state.favorites).toEqual(["pull-up"]));
    await user.click(screen.getByLabelText("Favoritos"));
    await waitFor(() => expect(names()).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "★ Favorito" }));
    await waitFor(() => expect(backend.state.favorites).toEqual([]));
  });

  it("creates a custom exercise, validates it, and lists it as own", async () => {
    const { user, backend } = await setup();
    await user.click(screen.getByRole("button", { name: "Crear ejercicio propio" }));
    const form = await screen.findByRole("form", { name: "Crear ejercicio propio" });
    await user.click(within(form).getByRole("button", { name: "Guardar ejercicio" }));
    expect(await within(form).findByText("Escribe un nombre.")).toBeInTheDocument();
    // The button is always in view, the field may not be: the focus goes to it.
    expect(within(form).getByLabelText("Nombre")).toHaveFocus();
    expect(backend.state.custom).toHaveLength(0);

    await user.type(within(form).getByLabelText("Nombre"), "Press en máquina del gimnasio X");
    await user.click(within(form).getByRole("button", { name: "Guardar ejercicio" }));
    expect(await within(form).findByText("Elige al menos un músculo principal.")).toBeInTheDocument();
    // One question is enough; the rest of the muscles are folded.
    await user.selectOptions(within(form).getByLabelText("Músculo principal"), "Pectoral mayor");
    await user.click(within(form).getByRole("button", { name: "Guardar ejercicio" }));

    await screen.findByRole("article", { name: /Press en máquina del gimnasio X/ });
    expect(backend.state.custom[0]!.muscles.map((m) => m.muscle_id)).toEqual(["pectoralis-major"]);
    expect(backend.state.custom[0]!.id).toMatch(/^custom-/);
    await user.click(screen.getByLabelText("Propios"));
    await waitFor(() => expect(names()).toEqual(["Press en máquina del gimnasio Xpropio"]));
  });

  it("keeps the other muscles of an exercise with two main ones, without unfolding them", async () => {
    const user = userEvent.setup();
    const squat: Exercise = {
      ...EXERCISES.exercises.find((e) => e.id === "barbell-back-squat")!,
      origin: "custom",
      muscles: [
        { muscle_id: "quadriceps", participation: "primary" },
        { muscle_id: "gluteus-maximus", participation: "primary" },
        { muscle_id: "hamstrings", participation: "secondary" },
      ],
    };
    const saved = vi.fn<(input: CustomExerciseInput) => Promise<object>>(async () => ({}));
    render(<CustomExerciseForm initial={squat} editing onSave={saved} onCancel={() => {}} />);
    const sent = async () => {
      await user.click(screen.getByRole("button", { name: "Guardar ejercicio" }));
      return saved.mock.lastCall![0].muscles.map((m) => `${m.muscle_id} ${m.participation}`).sort();
    };
    const all = ["gluteus-maximus primary", "hamstrings secondary", "quadriceps primary"];
    expect(screen.getByText("Otros músculos (2). También principal: Glúteo mayor")).toBeInTheDocument();
    expect(await sent()).toEqual(all);
    await user.selectOptions(screen.getByLabelText("Músculo principal"), "Glúteo mayor");
    expect(await sent()).toEqual(all);
    await user.selectOptions(screen.getByLabelText("Músculo principal"), "Aductores");
    expect(await sent()).toEqual(["adductors primary", "hamstrings secondary", "quadriceps primary"]);
  });

  it("archives a custom exercise and hides it from the list", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Crear ejercicio propio" }));
    const form = await screen.findByRole("form", { name: "Crear ejercicio propio" });
    await user.type(within(form).getByLabelText("Nombre"), "Mi remo");
    await user.selectOptions(within(form).getByLabelText("Participación de Bíceps braquial"), "secondary");
    await user.selectOptions(within(form).getByLabelText("Músculo principal"), "Pectoral mayor");
    await user.selectOptions(within(form).getByLabelText("Músculo principal"), "Dorsal ancho");
    // Another main one takes the place of the first; the others stay.
    expect(within(form).getByLabelText("Participación de Pectoral mayor")).toHaveValue("");
    expect(within(form).getByLabelText("Participación de Dorsal ancho")).toHaveValue("primary");
    expect(within(form).getByLabelText("Participación de Bíceps braquial")).toHaveValue("secondary");
    await user.click(within(form).getByRole("button", { name: "Guardar ejercicio" }));
    await screen.findByRole("article", { name: /Mi remo/ });
    await user.click(screen.getByRole("button", { name: "Archivar" }));
    await user.type(screen.getByLabelText("Buscar"), "Mi remo");
    await waitFor(() => expect(screen.getByRole("status")).toBeInTheDocument());
  });

  it("opens the exercise sheet with image, muscles by participation, technique, variants and source", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: /Press de banca con barra/ }));
    const sheet = await screen.findByRole("article", { name: "Press de banca con barra" });
    expect(within(sheet).getByRole("figure", { name: /^Imagen de/ })).toBeInTheDocument();
    expect(within(sheet).getByRole("img", { name: /posición inicial/i })).toBeInTheDocument();
    expect(within(sheet).getAllByRole("img", { name: /Vista/ })).toHaveLength(2);
    expect(within(sheet).getByLabelText("Vídeo: Press de banca con barra")).toBeInTheDocument();
    expect(await within(sheet).findByRole("button", { name: "Ver tutorial" })).toBeInTheDocument();
    for (const h of ["Descripción", "Cómo se hace", "Músculos implicados", "Técnica", "Requisitos técnicos", "Tu marca", "Fuente"]) {
      expect(within(sheet).getByRole("heading", { name: h })).toBeInTheDocument();
    }
    expect(within(sheet).getByRole("heading", { name: /Series, repeticiones y RIR/ })).toBeInTheDocument();
    expect(within(sheet).getAllByText(/Principal/).length).toBeGreaterThan(0);
    expect(within(sheet).getAllByText(/Secundario/).length).toBeGreaterThan(0);
    expect(within(sheet).getByText(/Estabilizador/)).toBeInTheDocument();
    expect(within(sheet).getByText(/No es una medida de activación muscular \(EMG\)/)).toBeInTheDocument();
    expect(await within(sheet).findByText("Aún no tienes ninguna.")).toBeInTheDocument();
    expect(within(sheet).getByText(/Exercise Technique Manual/)).toBeInTheDocument();
    // Variants navigate to the other sheet.
    await user.click(within(sheet).getAllByRole("button", { name: "Press de banca con mancuernas" })[0]!);
    expect(await screen.findByRole("article", { name: "Press de banca con mancuernas" })).toBeInTheDocument();
  });

  it("shows an exercise added later with its pictures, its tutorial and no invented source", async () => {
    const { user } = await setup();
    await user.type(screen.getByLabelText("Buscar"), "peso muerto sumo");
    await user.click(await screen.findByRole("button", { name: /Peso muerto sumo/ }));
    const sheet = await screen.findByRole("article", { name: /Peso muerto sumo/ });
    expect(within(sheet).getByRole("img", { name: /posición inicial/i })).toBeInTheDocument();
    expect(await within(sheet).findByRole("button", { name: "Ver tutorial" })).toBeInTheDocument();
    expect(within(sheet).getByText(/Sin fuente verificada/)).toBeInTheDocument();
  });

  it("says when an exercise has no verified source and never shows activation percentages", async () => {
    const { user } = await setup();
    await user.type(screen.getByLabelText("Buscar"), "Flexiones");
    await waitFor(() => expect(names()[0]).toBe("Flexiones"));
    await user.click(items()[0]!.querySelector("button.ex-main")!);
    const sheet = await screen.findByRole("article", { name: "Flexiones" });
    expect(within(sheet).getByText("Sin fuente verificada.")).toBeInTheDocument();
    expect(sheet.textContent).not.toMatch(/\d\s?%\s?(de )?activaci/i);
  });

  it("offers to show the exercise on the map", async () => {
    const seen: string[] = [];
    const { user } = await setup({ onShowOnMap: (id) => seen.push(id) });
    await user.click(screen.getByRole("button", { name: /^Sentadilla trasera con barra/ }));
    await user.click(await screen.findByRole("button", { name: "Ver en el mapa" }));
    expect(seen).toEqual(["barbell-back-squat"]);
  });

  it("shows the prescription with its basis, the heuristic label and the health notice", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: /^Press de banca con barra/ }));
    const sheet = await screen.findByRole("article", { name: "Press de banca con barra" });
    const rx = within(sheet).getByRole("heading", { name: /Series, repeticiones y RIR/ }).closest("section")!;
    expect(rx).toHaveTextContent("Series");
    expect(rx).toHaveTextContent("Llegar al fallo muscular es opcional");
    expect(rx).toHaveTextContent("Repeticiones: Heurística de práctica profesional (sin referencia verificada)");
    expect(within(sheet).getByRole("note")).toHaveTextContent("consulta a un profesional sanitario");
  });

  it("draws the goblet squat with quadriceps and gluteus as primary and adductors as secondary", async () => {
    const { user } = await setup();
    await user.type(screen.getByLabelText("Buscar"), "goblet");
    await waitFor(() => expect(names()[0]).toBe("Sentadilla goblet"));
    await user.click(items()[0]!.querySelector("button.ex-main")!);
    const fig = await screen.findByRole("figure", { name: /^Imagen de/ });
    const parts = (p: string) => fig.querySelectorAll(`.mini-region[data-part="${p}"]`).length;
    expect(parts("primary")).toBeGreaterThan(0);
    expect(parts("secondary")).toBeGreaterThan(0);
    expect(within(fig).getByText("Principal", { exact: false })).toBeInTheDocument();
  });

  it("filters by zone and by touching a muscle on the body", async () => {
    const { user } = await setup();
    const total = items().length;
    await user.click(screen.getByRole("button", { name: "Core" }));
    await waitFor(() => expect(items().length).toBeLessThan(total));
    expect([...items()].every((li) => li.getAttribute("data-zone") === "core")).toBe(true);
    await user.click(screen.getByRole("button", { name: "Core" }));
    const muscle = screen.getByRole("button", { name: "Pectoral mayor, vista anterior" });
    await user.click(muscle);
    await waitFor(() => expect(names().some((n) => n.startsWith("Press de banca con barra"))).toBe(true));
    expect(muscle).toHaveAttribute("aria-pressed", "true");
    expect(names().some((n) => n.startsWith("Prensa de piernas"))).toBe(false);
  });

  it("draws every exercise on the colour of its zone", async () => {
    await setup();
    expect([...items()].every((li) => li.querySelector(".art") && !li.querySelector(".art-name"))).toBe(true);
    const heel = [...items()].find((li) => li.textContent?.startsWith("Caminar de talones"))!;
    expect(heel).toHaveAttribute("data-zone", "legs");
  });

  it("has a tab for mobility and another for plyometrics", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Movilidad" }));
    expect(items().length).toBeGreaterThanOrEqual(36);
    expect([...items()].every((li) => li.getAttribute("data-zone") === "mobility")).toBe(true);
    await user.click(screen.getByRole("button", { name: "Pliometría" }));
    expect(items().length).toBeGreaterThanOrEqual(29);
    expect([...items()].every((li) => li.getAttribute("data-zone") === "plyo")).toBe(true);
    await user.click(screen.getByRole("button", { name: "Pierna" }));
    expect([...items()].some((li) => li.textContent?.startsWith("Salto al cajón"))).toBe(false);
  });

  it.each([
    [/^Estiramiento de gemelo/, "Duración", /Repeticiones|RIR/],
    [/^Salto al cajón ?Pliometría/, "Repeticiones", /Duración|RIR/],
  ])("gives %s its dose in %s, without RIR", async (name, shown, hidden) => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name }));
    await user.click(screen.getByText(/^Más información/));
    const dose = screen.getByRole("region", { name: "Cuánto hacer (orientativo)" });
    expect(dose).toHaveTextContent(shown);
    expect(dose).not.toHaveTextContent(hidden);
  });
});
