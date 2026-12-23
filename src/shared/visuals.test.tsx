import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { EXERCISES } from "../test/fixtures";
import { artUrls, ExerciseArt } from "./ExerciseArt";
import { LoadedBar } from "./LoadedBar";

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
    const { container } = render(<ExerciseArt exercise={byId("heel-walk")} moving />);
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
