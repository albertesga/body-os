import { useEffect, type ReactNode } from "react";

export type Screen = "map" | "library" | "plan" | "calendar" | "workout" | "history" | "assessment" | "goals" | "reports" | "recommendations" | "imports" | "settings";

const svg = (d: ReactNode) => (
  <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">
    {d}
  </svg>
);

type Item = { screen: Screen; label: string; icon: ReactNode };
type Group = { title: string; items: Item[] };

const GROUPS: Group[] = [
  {
    title: "Hoy",
    items: [
      { screen: "map", label: "Inicio", icon: svg(<><path d="M4 11.5 12 5l8 6.5" /><path d="M6 10.5V19h12v-8.5" /></>) },
      { screen: "workout", label: "Entrenar", icon: svg(<><path d="M6 8v8M18 8v8M3.5 10v4M20.5 10v4M6 12h12" /></>) },
      { screen: "calendar", label: "Calendario", icon: svg(<><rect x="4" y="5.5" width="16" height="14" rx="2" /><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4" /></>) },
    ],
  },
  {
    title: "Entrenamiento",
    items: [
      { screen: "plan", label: "Plan", icon: svg(<><path d="M8 6h11M8 12h11M8 18h11" /><path d="m3.5 6 1 1 2-2M3.5 12l1 1 2-2M3.5 18l1 1 2-2" /></>) },
      { screen: "library", label: "Ejercicios", icon: svg(<><circle cx="12" cy="7" r="2.5" /><path d="M12 9.5V15m0 0-3 5m3-5 3 5M7 11.5l5-2 5 2" /></>) },
      { screen: "history", label: "Historial", icon: svg(<><path d="M4 12a8 8 0 1 0 2.5-5.8L4 8.5" /><path d="M4 4v4.5h4.5M12 8v4.5l3 1.5" /></>) },
    ],
  },
  {
    title: "Progreso",
    items: [
      { screen: "assessment", label: "Evaluación", icon: svg(<><path d="M5 19V9m5 10V5m5 14v-7m5 7V8" /></>) },
      { screen: "goals", label: "Objetivos", icon: svg(<><circle cx="12" cy="12" r="8" /><circle cx="12" cy="12" r="4" /><circle cx="12" cy="12" r="0.8" /></>) },
      { screen: "reports", label: "Informes", icon: svg(<><path d="M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10A.5.5 0 0 1 7 20z" /><path d="M14 3.5V8h4M9.5 13h5M9.5 16.5h5" /></>) },
      { screen: "recommendations", label: "Recomendaciones", icon: svg(<><path d="M9 18h6M10 21h4M12 3.5a5.5 5.5 0 0 0-3.2 10c.7.5 1.2 1.3 1.2 2.2V16h4v-.3c0-.9.5-1.7 1.2-2.2a5.5 5.5 0 0 0-3.2-10z" /></>) },
      { screen: "imports", label: "Importar", icon: svg(<><path d="M12 4v10m0 0-3.5-3.5M12 14l3.5-3.5" /><path d="M5 15v3.5a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V15" /></>) },
    ],
  },
];

const SETTINGS: Item = {
  screen: "settings",
  label: "Ajustes",
  icon: svg(<><circle cx="12" cy="12" r="3" /><path d="M12 3.5v2.3M12 18.2v2.3M3.5 12h2.3M18.2 12h2.3M6 6l1.6 1.6M16.4 16.4 18 18M18 6l-1.6 1.6M7.6 16.4 6 18" /></>),
};

/** Position in the menu (1-based) → destination, for the ⌘1…⌘9 shortcuts. */
export const SHORTCUTS: Screen[] = GROUPS.flatMap((g) => g.items.map((i) => i.screen)).slice(0, 9);

function isTyping(t: EventTarget | null) {
  const el = t as HTMLElement | null;
  return !!el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable);
}

export function Sidebar(props: { current: Screen; name: string; onNavigate: (s: Screen) => void }) {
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
        Body<span>OS</span>
      </div>
      <nav aria-label="Principal">
        {GROUPS.map((g) => (
          <div className="nav-group" key={g.title} role="group" aria-label={g.title}>
            <p className="nav-group-title" aria-hidden="true">{g.title}</p>
            {g.items.map(button)}
          </div>
        ))}
      </nav>
      <div className="sidebar-foot">
        {button(SETTINGS)}
        <span className="greeting muted" title={`Hola, ${props.name}`}>Hola, {props.name}</span>
      </div>
    </aside>
  );
}
