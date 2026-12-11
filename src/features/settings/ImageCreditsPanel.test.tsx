import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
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
    expect(screen.getAllByText(/^\d+ ejercicios$/)).toHaveLength(2);
  });

  it("opens on the credits tab when asked", async () => {
    mockBackend({ profile: PROFILE });
    render(<SettingsScreen profile={PROFILE} initialSection="credits" onSaved={() => {}} onClose={() => {}} />);
    expect(screen.getByRole("heading", { level: 1, name: "Créditos" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Workout Guide" })).toBeInTheDocument();
  });
});
