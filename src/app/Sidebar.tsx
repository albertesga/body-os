import { useEffect, type ReactNode } from "react";
import type { Screen } from "./routes";

const svg = (d: ReactNode) => (
  <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">
    {d}
  </svg>
);

type Item = { screen: Screen; label: string; icon: ReactNode };

const WEEK: Item = { screen: "week", label: "Semana", icon: svg(<path d="M4 5h16v15H4zM8 9v7M12 9v4M16 9v9" />) };

/** The training module. Comida and Aprender will get their own group with their screens. */
const BODY: Item[] = [
  { screen: "today", label: "Hoy", icon: svg(<path d="M4 11 12 4l8 7v9H4z" />) },
  { screen: "plan", label: "Plan", icon: svg(<path d="M4 6h16v14H4zM4 11h16M9 3v5M15 3v5" />) },
  { screen: "exercises", label: "Ejercicios", icon: svg(<path d="M3 12h18M6 7v10M18 7v10" />) },
  { screen: "goals", label: "Objetivos", icon: svg(<path d="M6 21V4h12l-3 4 3 4H6" />) },
  { screen: "progress", label: "Progreso", icon: svg(<path d="M4 19 10 12l4 3 6-9" />) },
];

const SETTINGS: Item = {
  screen: "settings",
  label: "Ajustes",
  icon: svg(<><circle cx="12" cy="12" r="3" /><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2 2M16 16l2 2M18 6l-2 2M8 16l-2 2" /></>),
};

/** Position in the menu (1-based) → destination, for the ⌘1…⌘6 shortcuts. */
export const SHORTCUTS: Screen[] = [WEEK, ...BODY].map((i) => i.screen);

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
        {button(WEEK)}
        <div className="nav-group" role="group" aria-labelledby="nav-body">
          <p id="nav-body">Cuerpo</p>
          {BODY.map(button)}
        </div>
      </nav>
      {button(SETTINGS)}
    </aside>
  );
}
