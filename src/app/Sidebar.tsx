import { useEffect, type ReactNode } from "react";
import type { Screen } from "./routes";

const svg = (d: ReactNode) => (
  <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">
    {d}
  </svg>
);

type Item = { screen: Screen; label: string; icon: ReactNode };

/** Common to every module. */
const SHARED: Item[] = [
  { screen: "today", label: "Hoy", icon: svg(<path d="M4 11 12 4l8 7v9H4z" />) },
  { screen: "week", label: "Semana", icon: svg(<path d="M4 5h16v15H4zM8 9v7M12 9v4M16 9v9" />) },
];

const BODY: Item[] = [
  { screen: "plan", label: "Plan", icon: svg(<path d="M4 6h16v14H4zM4 11h16M9 3v5M15 3v5" />) },
  { screen: "exercises", label: "Ejercicios", icon: svg(<path d="M3 12h18M6 7v10M18 7v10" />) },
  { screen: "goals", label: "Objetivos", icon: svg(<path d="M6 21V4h12l-3 4 3 4H6" />) },
  { screen: "progress", label: "Progreso", icon: svg(<path d="M4 19 10 12l4 3 6-9" />) },
  { screen: "matches", label: "Partidos", icon: svg(<><ellipse cx="12" cy="9" rx="6" ry="6.5" /><path d="M12 15.5V21M10 7.5h.01M14 7.5h.01M12 11h.01" /></>) },
];

const FOOD: Item[] = [
  { screen: "recipes", label: "Recetas", icon: svg(<path d="M4 12h16a8 8 0 0 1-16 0zM8 8c0-2 2-2 2-4M13 8c0-2 2-2 2-4" />) },
  { screen: "shopping", label: "Compra", icon: svg(<path d="M4 9h16l-2 11H6zM9 9l2-5M15 9l-2-5" />) },
  { screen: "nutrition", label: "Nutrición", icon: svg(<path d="M5 20V11M12 20V5M19 20v-7" />) },
];

const LEARN: Item[] = [
  { screen: "path", label: "Camino", icon: svg(<><circle cx="6" cy="19" r="2" /><circle cx="18" cy="5" r="2" /><path d="M8 19h7a3.5 3.5 0 0 0 0-7H9a3.5 3.5 0 0 1 0-7h7" /></>) },
  { screen: "practice", label: "Practicar", icon: svg(<path d="M13 3 5 14h6l-1 7 8-11h-6z" />) },
  { screen: "cards", label: "Biblioteca", icon: svg(<path d="M5 4h4v16H5zM9 4h4v16H9zM14.5 5l3.8-1 3.2 15-3.8 1z" />) },
  { screen: "learning", label: "Avance", icon: svg(<path d="M4 20h4v-5h5v-5h5V5h2" />) },
];

/** One group per module. */
const MODULES = [
  { id: "nav-body", name: "Cuerpo", items: BODY },
  { id: "nav-food", name: "Comida", items: FOOD },
  { id: "nav-learn", name: "Aprender", items: LEARN },
];

const SETTINGS: Item = {
  screen: "settings",
  label: "Ajustes",
  icon: svg(<><circle cx="12" cy="12" r="3" /><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2 2M16 16l2 2M18 6l-2 2M8 16l-2 2" /></>),
};

/** Position in the menu (1-based) → destination, for the ⌘1…⌘9 shortcuts: there are no more
 * digits, so the ones after the ninth have none. «Partidos» came later and goes without one, so
 * that the rest keep theirs. */
export const SHORTCUTS: Screen[] = [...SHARED, ...MODULES.flatMap((m) => m.items)]
  .map((i) => i.screen)
  .filter((s) => s !== "matches")
  .slice(0, 9);

function isTyping(t: EventTarget | null) {
  const el = t as HTMLElement | null;
  return !!el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable);
}

export function Sidebar(props: { current: Screen; onNavigate: (s: Screen) => void }) {
  const { current, onNavigate } = props;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || isTyping(e.target)) return;
      const n = Number(e.key);
      const target = Number.isInteger(n) && n >= 1 ? SHORTCUTS[n - 1] : undefined;
      if (!target) return;
      e.preventDefault();
      onNavigate(target);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onNavigate]);

  const button = (item: Item) => {
    const n = SHORTCUTS.indexOf(item.screen) + 1;
    return (
      <button
        key={item.screen}
        type="button"
        className="nav-btn"
        title={n ? `${item.label} (⌘${n})` : item.label}
        aria-current={current === item.screen ? "page" : undefined}
        onClick={() => onNavigate(item.screen)}
      >
        {item.icon}
        <span className="nav-label">{item.label}</span>
      </button>
    );
  };
  return (
    <aside className="sidebar">
      <div className="brand">
        Plan<span>OS</span>
      </div>
      <nav aria-label="Principal">
        {SHARED.map(button)}
        {MODULES.map((m) => (
          <div key={m.id} className="nav-group" role="group" aria-labelledby={m.id}>
            <p id={m.id}>{m.name}</p>
            {m.items.map(button)}
          </div>
        ))}
      </nav>
      {button(SETTINGS)}
    </aside>
  );
}
