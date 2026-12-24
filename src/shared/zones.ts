// Zones: how the UI groups and colours exercises, sessions and muscles. Presentation only;
// the kind, the movement pattern and the muscles come from the catalog. Mobility and jumps
// are their own zones, whatever the body part.
import type { Exercise } from "../ipc/bindings/Exercise";
import type { MovementPattern } from "../ipc/bindings/MovementPattern";

export type Zone = "push" | "pull" | "legs" | "core" | "mobility" | "plyo";

export const ZONES: Zone[] = ["push", "pull", "legs", "core", "mobility", "plyo"];

export const ZONE_LABELS: Record<Zone, string> = { push: "Empuje", pull: "Tirón", legs: "Pierna", core: "Core", mobility: "Movilidad", plyo: "Pliometría" };

/** Background and text of each zone. Mirrors `[data-zone]` in styles.css (checked by test). */
export const ZONE_COLORS: Record<Zone, { bg: string; on: string }> = {
  push: { bg: "#da1f2c", on: "#ffffff" },
  pull: { bg: "#1456c8", on: "#ffffff" },
  legs: { bg: "#f7b500", on: "#111111" },
  core: { bg: "#0a8445", on: "#ffffff" },
  mobility: { bg: "#6b3fb5", on: "#ffffff" },
  plyo: { bg: "#ff7a1a", on: "#111111" },
};

const PATTERN_ZONE: Partial<Record<MovementPattern, Zone>> = {
  squat: "legs",
  hinge: "legs",
  lunge: "legs",
  "isolation-lower": "legs",
  "horizontal-push": "push",
  "vertical-push": "push",
  "horizontal-pull": "pull",
  "vertical-pull": "pull",
  "trunk-flexion": "core",
  "anti-lateral-flexion": "core",
  "anti-rotation": "core",
  "anti-extension": "core",
  rotation: "core",
};

const MUSCLE_ZONE: Record<string, Zone> = {
  "pectoralis-major": "push",
  "deltoid-anterior": "push",
  "deltoid-lateral": "push",
  "triceps-brachii": "push",
  "latissimus-dorsi": "pull",
  trapezius: "pull",
  rhomboids: "pull",
  "deltoid-posterior": "pull",
  "biceps-brachii": "pull",
  brachialis: "pull",
  "forearm-flexors": "pull",
  "forearm-extensors": "pull",
  "rectus-abdominis": "core",
  obliques: "core",
  "transversus-abdominis": "core",
  "erector-spinae": "core",
  quadriceps: "legs",
  hamstrings: "legs",
  "gluteus-maximus": "legs",
  "gluteus-medius": "legs",
  adductors: "legs",
  gastrocnemius: "legs",
  soleus: "legs",
  "tibialis-anterior": "legs",
};

export function zoneOfMuscle(muscleId: string): Zone {
  return MUSCLE_ZONE[muscleId] ?? "core";
}

/** Zone of an exercise: mobility and jumps by kind; the rest by pattern when it is clear, else by
 * its first primary muscle. */
export function zoneOf(e: Pick<Exercise, "pattern" | "muscles" | "prescription_kind">): Zone {
  if (e.prescription_kind === "mobility") return "mobility";
  if (e.prescription_kind === "plyometric") return "plyo";
  const byPattern = PATTERN_ZONE[e.pattern];
  if (byPattern) return byPattern;
  const first = e.muscles.find((m) => m.participation === "primary") ?? e.muscles[0];
  return first ? zoneOfMuscle(first.muscle_id) : "core";
}

/** Relative luminance contrast of two #rrggbb colours (WCAG 2.2, 1.4.3). */
export function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const c = [1, 3, 5].map((i) => {
      const v = parseInt(hex.slice(i, i + 2), 16) / 255;
      return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}
