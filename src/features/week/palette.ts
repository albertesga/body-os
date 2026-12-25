// Colours of the week themes. The ids come from Rust; here only how each one looks. The
// first four are the plate colours of the body zones, so the whole app shares one palette.
import type { ThemeColor } from "../../ipc/bindings/ThemeColor";
import { ZONE_COLORS } from "../../shared/zones";

export const THEME_COLORS: Record<ThemeColor, { bg: string; on: string; label: string }> = {
  red: { ...ZONE_COLORS.push, label: "Rojo" },
  blue: { ...ZONE_COLORS.pull, label: "Azul" },
  yellow: { ...ZONE_COLORS.legs, label: "Amarillo" },
  green: { ...ZONE_COLORS.core, label: "Verde" },
  ink: { bg: "#111111", on: "#ffffff", label: "Negro" },
  violet: { bg: "#5a49e0", on: "#ffffff", label: "Violeta" },
  brown: { bg: "#9a4a00", on: "#ffffff", label: "Marrón" },
};

export const COLOR_IDS = Object.keys(THEME_COLORS) as ThemeColor[];

/** Sets the block colours that the stylesheet reads (`--z` and `--on`). */
export function colorVars(color: ThemeColor | undefined): React.CSSProperties {
  const c = THEME_COLORS[color ?? "ink"];
  return { "--z": c.bg, "--on": c.on } as React.CSSProperties;
}
