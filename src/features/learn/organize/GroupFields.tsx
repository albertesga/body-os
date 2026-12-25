// Where a card is kept: its topics, its collections and its tags.
import { useState } from "react";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { groupsOf, type Group } from "./groups";

type Value = { topicIds: number[]; collectionIds: number[]; tags: string[] };
const organization = () => tools.getOrganization();

export function GroupFields({ value, domainId, onChange }: { value: Value; domainId: string; onChange: (patch: Partial<Value>) => void }) {
  const load = useLoad(organization);
  const [tags, setTags] = useState(value.tags.join(", "));
  const topics = groupsOf(load.data?.topics ?? []).filter((t) => t.domainId === null || t.domainId === domainId);
  const collections = groupsOf(load.data?.collections ?? []);
  return (
    <>
      <Problem text={load.error} />
      <Chosen label="Temas" add="Añadir a un tema" all={topics} ids={value.topicIds} onChange={(topicIds) => onChange({ topicIds })} />
      <Chosen label="Colecciones" add="Añadir a una colección" all={collections} ids={value.collectionIds} onChange={(collectionIds) => onChange({ collectionIds })} />
      <label>
        Etiquetas, separadas por comas
        <input
          value={tags}
          onChange={(e) => {
            setTags(e.target.value);
            onChange({ tags: e.target.value.split(",").map((t) => t.trim()).filter(Boolean) });
          }}
        />
      </label>
    </>
  );
}

function Chosen({ label, add, all, ids, onChange }: { label: string; add: string; all: Group[]; ids: number[]; onChange: (ids: number[]) => void }) {
  const chosen = all.filter((g) => ids.includes(g.id));
  if (all.length === 0) return null;
  return (
    <div className="chosen" role="group" aria-label={label}>
      <label>
        {label}
        <select value="" onChange={(e) => onChange([...ids, Number(e.target.value)])}>
          <option value="">{add}</option>
          {all
            .filter((g) => !ids.includes(g.id))
            .map((g) => (
              <option key={g.id} value={g.id}>
                {g.option}
              </option>
            ))}
        </select>
      </label>
      {chosen.length > 0 && (
        <ul className="pills">
          {chosen.map((g) => (
            <li key={g.id}>
              {g.path}{" "}
              <button type="button" aria-label={`Quitar de ${g.path}`} onClick={() => onChange(ids.filter((i) => i !== g.id))}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
