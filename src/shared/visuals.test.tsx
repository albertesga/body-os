import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { EXERCISES } from "../test/fixtures";
import { artUrls, ExerciseArt } from "./ExerciseArt";
import { BodyFigure } from "./BodyFigure";
import { LoadedBar } from "./LoadedBar";
import { CATEGORY_PICTURE, EQUIPMENT_PICTURE, GOAL_PICTURE, METRIC_PICTURE, metricPicture, pictureOf } from "./pictures";

const byId = (id: string) => EXERCISES.exercises.find((e) => e.id === id)!;

describe("ExerciseArt", () => {
  it("draws both positions when moving and only the first one when still", () => {
    const { container, rerender } = render(<ExerciseArt exercise={byId("barbell-bench-press")} moving />);
    expect(screen.getByRole("img", { name: `Ilustración: ${byId("barbell-bench-press").name.es}` })).toHaveAttribute("data-moving", "true");
    expect(container.querySelectorAll(".art-frame")).toHaveLength(2);
    rerender(<ExerciseArt exercise={byId("barbell-bench-press")} />);
    expect(container.querySelectorAll(".art-frame")).toHaveLength(1);
  });

  it("orders start before end", () => {
    const [first, second] = artUrls(byId("barbell-bench-press"));
    expect(first).toMatch(/start/);
    expect(second).toMatch(/end/);
  });

  it("shows the name instead of a hole when there is no illustration", () => {
    const { container } = render(<ExerciseArt exercise={{ ...byId("heel-walk"), media: [] }} moving />);
    expect(container.querySelector(".art-name")).toHaveTextContent(byId("heel-walk").name.es);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
});

describe("LoadedBar", () => {
  it("draws one plate per unit and says it in words", () => {
    const { container } = render(<LoadedBar label="1 de 3 sesiones" plates={[{ zone: "push", done: true }, { zone: "pull", done: false }, { zone: "push", done: false }]} />);
    expect(screen.getByRole("img", { name: "1 de 3 sesiones" })).toBeInTheDocument();
    expect(container.querySelectorAll(".plate")).toHaveLength(3);
    expect(container.querySelectorAll(".plate[data-done]")).toHaveLength(1);
  });
});

describe("pictures", () => {
  it("only uses exercises that exist and have an illustration", () => {
    const map = new Map(EXERCISES.exercises.map((e) => [e.id, e]));
    for (const id of [GOAL_PICTURE, EQUIPMENT_PICTURE, CATEGORY_PICTURE, METRIC_PICTURE].flatMap((m) => Object.values<string | null>(m)).filter((x) => x !== null)) {
      const { exercise } = pictureOf([id], map);
      expect(exercise?.id, id).toBe(id);
      expect(artUrls(exercise!), id).not.toHaveLength(0);
    }
  });

  it("draws no exercise for a test at rest or walking", () => {
    const map = new Map(EXERCISES.exercises.map((e) => [e.id, e]));
    for (const id of ["resting-heart-rate", "six-minute-walk"]) expect(metricPicture(id, "cardio", map).exercise, id).toBeUndefined();
    expect(metricPicture("pull-up-max-reps", "strength-endurance", map).exercise?.id).toBe("pull-up");
  });

  it("falls back to no picture without a library", () => {
    expect(pictureOf(["pull-up"], undefined)).toEqual({ exercise: undefined, zone: "core" });
  });
});

describe("BodyFigure", () => {
  it("paints the given muscles in their zone and leaves the rest grey", () => {
    const { container } = render(
      <BodyFigure label="Pectoral" painted={[{ region_id: "pectoralis-major-clavicular", muscle_id: "pectoralis-major" }]} idle={[{ region_id: "quadriceps", muscle_id: "quadriceps" }]} />,
    );
    expect(screen.getByRole("img", { name: "Pectoral" })).toBeInTheDocument();
    const painted = container.querySelectorAll('.figure-muscle[data-zone="push"]');
    expect(painted).toHaveLength(1);
    expect(container.querySelectorAll(".figure-muscle:not([data-zone])").length).toBeGreaterThan(0);
  });
});
