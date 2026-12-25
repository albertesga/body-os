// Goals reached and goals left, to look back or to take one up again.
import { useCallback } from "react";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { isOpen } from "./goals";

export function PastGoalsLayer(props: { onClose: () => void; onOpen: (id: number) => void }) {
  const load = useLoad(useCallback(() => tools.getGoals(), []));
  return (
    <Layer label="Metas terminadas" onClose={props.onClose}>
      <div className="wide-sheet narrow">
        <h1>Metas terminadas</h1>
        <Problem text={load.error} />
        <ul className="rows">
          {(load.data?.goals ?? [])
            .filter((g) => !isOpen(g))
            .map((g) => (
              <li key={g.id}>
                <button type="button" onClick={() => props.onOpen(g.id)}>
                  <b>{g.title}</b>
                  <span>
                    {g.status === "achieved" ? "Conseguida" : "La dejaste"}, {g.progress.current} de {g.progress.target}
                  </span>
                </button>
              </li>
            ))}
        </ul>
      </div>
    </Layer>
  );
}
