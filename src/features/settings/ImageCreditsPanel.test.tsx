import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import photos from "../../../crates/food/resources/recipes/photos.json";
import videos from "../../../crates/food/resources/recipes/videos.json";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { EXERCISES, mockBackend, PROFILE } from "../../test/fixtures";
import { groupCredits, ImageCreditsPanel } from "./ImageCreditsPanel";
import { SettingsScreen } from "./SettingsScreen";

describe("ImageCreditsPanel", () => {
  it("groups images by source with licence and number of exercises", () => {
    const groups = groupCredits(EXERCISES.exercises as Exercise[]);
    const names = groups.map((g) => g.credit.source_name);
    expect(names).toContain("Everkinetic open data");
    expect(names).toContain("Workout Guide");
    expect(names).toContain("Body OS");
    expect(groups.every((g) => g.credit.license === "CC BY-SA 4.0")).toBe(true);
    const total = groups.reduce((n, g) => n + g.exercises.length, 0);
    expect(total).toBeGreaterThanOrEqual(95);
  });

  it("lists the sources in Ajustes → Créditos", async () => {
    mockBackend({ profile: PROFILE });
    render(<ImageCreditsPanel />);
    expect(await screen.findByRole("heading", { name: "Everkinetic open data" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Workout Guide" })).toBeInTheDocument();
    expect(screen.getAllByText(/CC BY-SA 4\.0/).length).toBeGreaterThanOrEqual(2);
    expect(screen.getByText("Bryl Lim")).toBeInTheDocument();
    // Our own drawings, and our own clips.
    expect(screen.getAllByRole("heading", { name: "Body OS" })).toHaveLength(2);
    expect(screen.getAllByText(/^\d+ ejercicios$/)).toHaveLength(5);
  });

  it("credits the clips with their author, licence, changes and exercises", async () => {
    mockBackend({ profile: PROFILE });
    render(<ImageCreditsPanel />);
    expect(await screen.findByRole("heading", { name: "Vídeos de los ejercicios" })).toBeInTheDocument();
    // Only its own source: the credits of the recipes load on their own and share licences.
    const source = within(screen.getByText("FitnessScape").closest("article")!);
    expect(source.getByText(/CC BY 3\.0/)).toBeInTheDocument();
    expect(source.getByText(/rótulo original sustituido/)).toBeInTheDocument();
    expect(source.getByText(/^Dominada.*Sentadilla trasera con barra$/)).toBeInTheDocument();
  });

  it("opens on the credits tab when asked", async () => {
    mockBackend({ profile: PROFILE });
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} initialSection="credits" onSaved={() => {}} onRestored={() => {}} onClose={() => {}} />);
    expect(screen.getByRole("heading", { level: 1, name: "Ajustes" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Workout Guide" })).toBeInTheDocument();
  });

  it("credits every photo and video of the recipes with its author, licence and origin", async () => {
    mockBackend({ profile: PROFILE });
    const user = userEvent.setup();
    render(<ImageCreditsPanel />);
    await user.click(await screen.findByText(`Fotos (${Object.keys(photos).length})`));
    await user.click(screen.getByText(`Vídeos (${videos.videos.length})`));
    const one = photos["salmon-teriyaki-plate"];
    const credit = screen.getByText((t) => t.includes(one.sourceUrl));
    expect(credit).toHaveTextContent(`«${one.title}», ${one.license} (${one.licenseUrl}).`);
    expect(credit.closest("li")).toHaveTextContent(one.author);
    for (const c of [...Object.values(photos), ...videos.videos]) expect([c.author, c.license, c.sourceUrl].every(Boolean), c.title).toBe(true);
  });
});
