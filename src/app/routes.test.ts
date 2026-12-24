import { describe, expect, it } from "vitest";
import { routeForDestination, routeOf } from "./routes";

describe("routes", () => {
  it("opens Progress on its summary and the rest on themselves", () => {
    expect(routeOf("progress")).toEqual({ screen: "progress", view: "summary" });
    expect(routeOf("today")).toEqual({ screen: "today" });
  });

  it("maps every recommendation destination to a screen of the new menu", () => {
    expect(routeForDestination("plan", null)).toEqual({ screen: "plan" });
    expect(routeForDestination("library", null)).toEqual({ screen: "exercises" });
    expect(routeForDestination("goal", "7")).toEqual({ screen: "goals", goalId: 7 });
    expect(routeForDestination("goal", null)).toEqual({ screen: "goals", goalId: null });
    expect(routeForDestination("assessment", "body-mass")).toEqual({ screen: "progress", view: "assessment", metricId: "body-mass" });
    expect(routeForDestination("history", "pull-up")).toEqual({ screen: "progress", view: "history", historyTab: "progress" });
    expect(routeForDestination("history", null)).toEqual({ screen: "progress", view: "history", historyTab: "records" });
  });
});
