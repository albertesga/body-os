// A planned meal that was not eaten as planned: before logging it, or to correct it afterwards.
import { useCallback } from "react";
import type { PlannedMeal } from "../../../ipc/bindings/PlannedMeal";
import type { LoggedFood } from "../../../ipc/bindings/food/LoggedFood";
import { foodApi } from "../../../ipc/foodApi";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { LogLayer, type LogStart } from "./LogLayer";

type Props = { meal: PlannedMeal; today: string; onClose: () => void; onLogged: (l: LoggedFood) => void };

export function MealLogLayer(props: Props) {
  const { meal: m } = props;
  if (m.status !== "completed") return <LogLayer {...props} start={{ kind: "planned", meal_id: m.id }} />;
  return <Correct {...props} />;
}

function Correct(props: Props) {
  const { id, date } = props.meal;
  const { data, error } = useLoad(
    useCallback(async (): Promise<LogStart | null> => {
      const day = await foodApi.getDayDetail(date);
      const log = day.eaten.find((e) => e.meal_id === id);
      return log ? { kind: "log", log_id: log.log_id } : null;
    }, [id, date]),
  );
  if (data) return <LogLayer {...props} start={data} />;
  return (
    <Layer label="Corregir lo apuntado" onClose={props.onClose}>
      <div className="layer-form" data-module="food">
        {error || data === null ? (
          <p className="banner banner-error" role="alert">
            {error ?? "Este registro ya no está. Cierra y vuelve a abrir la comida."}
          </p>
        ) : (
          <p className="loading">Cargando…</p>
        )}
      </div>
    </Layer>
  );
}

/** What to say after logging something with a food the user does not eat. */
export const loggedText = (l: LoggedFood) => ["Apuntado.", ...l.warnings].join(" ");
