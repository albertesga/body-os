// Browser preview of the whole app with a simulated backend: `npm run preview:demo`.
// Query: ?onboarding, ?empty, ?broken (the data do not open), ?noaccess (macOS forgot the calendar), ?active (workout in progress), ?food=off (not set up) or
// ?sunday (13 of December at 17:00),
// ?food=adopt (there is data of Food OS); ?learn= the same for Aprender. The clock says 13:20.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "../src/app/App";
import "../src/app/styles.css";
import "../src/app/flow.css";
import "../src/app/week.css";
import "../src/app/food.css";
import "../src/app/learn.css";
import { installDemoBackend } from "./demoBackend";

const q = new URLSearchParams(location.search);
installDemoBackend({ onboarding: q.has("onboarding"), empty: q.has("empty"), activeWorkout: q.has("active"), broken: q.has("broken"), noAccess: q.has("noaccess"), padel: q.has("padel"), food: (q.get("food") as "off" | "adopt" | null) ?? undefined, learn: (q.get("learn") as "off" | "adopt" | null) ?? undefined, music: q.has("music") ? Number(q.get("music")) : undefined });
// The day of the demo is fixed: its hour too, to show what comes next.
const RealDate = Date;
const sunday = q.has("sunday");
const ahead = (sunday ? new RealDate(2026, 11, 13, 17) : new RealDate(2026, 11, 10, 13, 20)).getTime() - RealDate.now();
class DemoDate extends RealDate {
  constructor(...a: unknown[]) {
    super(...((a.length > 0 ? a : [DemoDate.now()]) as [number]));
  }
  static override now = () => RealDate.now() + ahead;
}
globalThis.Date = DemoDate as DateConstructor;
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App today={sunday ? "2026-12-13" : "2026-12-10"} />
  </StrictMode>,
);
