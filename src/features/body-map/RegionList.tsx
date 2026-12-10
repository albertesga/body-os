import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { BodySection } from "../../ipc/bindings/BodySection";

const SECTIONS: { id: BodySection; label: string }[] = [
  { id: "upper-body", label: "Tren superior" },
  { id: "core", label: "Core" },
  { id: "lower-body", label: "Tren inferior" },
];

/** Every region as a checkbox list: an alternative to the map, deep muscles included. */
export function RegionList(props: {
  catalog: AnatomyCatalog;
  selected: ReadonlySet<string>;
  activeId: string | null;
  onToggle: (id: string) => void;
  onShow: (id: string) => void;
}) {
  const groupSection = new Map(props.catalog.groups.map((g) => [g.id, g.section]));
  return (
    <nav className="region-list" aria-label="Lista de músculos">
      {SECTIONS.map((s) => (
        <section key={s.id}>
          <h3>{s.label}</h3>
          <ul>
            {props.catalog.regions
              .filter((r) => !r.deprecated && groupSection.get(r.group_id) === s.id)
              .map((r) => (
                <li key={r.id} data-active={props.activeId === r.id || undefined}>
                  <label>
                    <input type="checkbox" checked={props.selected.has(r.id)} onChange={() => props.onToggle(r.id)} />
                    <span>{r.common_name.es}</span>
                  </label>
                  <button type="button" className="link-btn" aria-label={`Ver ${r.common_name.es}`} onClick={() => props.onShow(r.id)}>
                    ›
                  </button>
                </li>
              ))}
          </ul>
        </section>
      ))}
    </nav>
  );
}
