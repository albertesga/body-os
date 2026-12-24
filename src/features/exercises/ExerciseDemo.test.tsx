import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { EXERCISES } from "../../test/fixtures";
import { ExerciseDemo } from "./ExerciseDemo";
import { mediaUrl } from "./media";

const byId = (id: string) => EXERCISES.exercises.find((e) => e.id === id) as Exercise;

describe("ExerciseDemo", () => {
  it("shows start and end positions with the credit, next to the technique steps", async () => {
    const onOpenCredits = vi.fn();
    render(<ExerciseDemo exercise={byId("barbell-bench-press")} onOpenCredits={onOpenCredits} />);
    expect(screen.getByRole("img", { name: /posición inicial/i })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /posición final/i })).toBeInTheDocument();
    expect(screen.getByText("Posición inicial")).toBeInTheDocument();
    expect(screen.getByText(/Everkinetic · CC BY-SA 4\.0/)).toBeInTheDocument();
    expect(screen.getByText(/Baja la barra controlada/)).toBeInTheDocument();
    expect(screen.queryByText(/variante parecida/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Créditos" }));
    expect(onOpenCredits).toHaveBeenCalled();
  });

  it("warns when the image shows a close variant", () => {
    render(<ExerciseDemo exercise={byId("single-leg-kettlebell-romanian-deadlift")} />);
    expect(screen.getByRole("note")).toHaveTextContent("Imagen de una variante parecida: Con dos mancuernas");
  });

  it("keeps only the text when there is no licensed image", () => {
    render(<ExerciseDemo exercise={{ ...byId("heel-walk"), media: [] }} />);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(screen.queryByText(/Ilustración/)).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Técnica" })).toBeInTheDocument();
  });

  it("shows the tips in sight, next to the technique, and credits our own drawings", () => {
    const jump = byId("box-jump");
    render(<ExerciseDemo exercise={jump} />);
    expect(screen.getByRole("heading", { name: "Consejos" })).toBeInTheDocument();
    expect(jump.tips!.length).toBeGreaterThanOrEqual(2);
    for (const t of jump.tips!) expect(screen.getByText(t)).toBeVisible();
    expect(screen.getByText(/Ilustración: Body OS/)).toBeInTheDocument();
  });

  it("shows the usual mistakes with their fix, and what it is for on court", () => {
    const bound = byId("lateral-bound");
    const { rerender } = render(<ExerciseDemo exercise={bound} />);
    expect(screen.getByRole("heading", { name: "Hazlo bien" })).toBeVisible();
    for (const m of bound.coaching!.mistakes) {
      expect(screen.getByText(m.wrong)).toBeVisible();
      expect(screen.getByText(m.fix)).toBeVisible();
    }
    for (const t of [bound.coaching!.check, bound.coaching!.advance, bound.coaching!.on_court!]) expect(screen.getByText(t)).toBeVisible();
    rerender(<ExerciseDemo exercise={byId("box-jump")} />);
    expect(screen.queryByText("En la pista")).not.toBeInTheDocument();
    rerender(<ExerciseDemo exercise={{ ...bound, coaching: undefined }} />);
    expect(screen.queryByRole("heading", { name: "Hazlo bien" })).not.toBeInTheDocument();
  });

  it("bundles every image the catalog declares", () => {
    const missing = EXERCISES.exercises.flatMap((e) => (e.media ?? []).filter((m) => !mediaUrl(m.file)).map((m) => m.file));
    expect(missing).toEqual([]);
  });
});
