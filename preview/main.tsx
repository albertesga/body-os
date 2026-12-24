// Browser preview of the whole app with a simulated backend: `npm run preview:demo`.
// Query: ?onboarding, ?empty, ?active (workout in progress).
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "../src/app/App";
import "../src/app/styles.css";
import "../src/app/flow.css";
import "../src/app/week.css";
import { installDemoBackend } from "./demoBackend";

const q = new URLSearchParams(location.search);
installDemoBackend({ onboarding: q.has("onboarding"), empty: q.has("empty"), activeWorkout: q.has("active") });
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App today="2026-12-10" />
  </StrictMode>,
);
