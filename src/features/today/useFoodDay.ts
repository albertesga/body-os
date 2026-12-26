import { useCallback } from "react";
import { api } from "../../ipc/api";
import type { FoodDay } from "../../ipc/bindings/FoodDay";
import { useLoad } from "../../shared/useLoad";

/** `off` while the food module is not set up: Today is then the one of the training alone. */
export type FoodToday = { kind: "loading" | "failed" } | { kind: "off"; adoptable: boolean } | { kind: "ready"; day: FoodDay };

export function useFoodDay(today: string): FoodToday & { reload: () => void } {
  const { data, error, reload } = useLoad(
    useCallback(async (): Promise<FoodToday> => {
      const { status, adoptable } = await api.getFoodState();
      if (status === "unavailable") return { kind: "failed" };
      return status === "ready" ? { kind: "ready", day: await api.getFoodDay(today) } : { kind: "off", adoptable };
    }, [today]),
  );
  return { ...(error ? { kind: "failed" as const } : (data ?? { kind: "loading" as const })), reload };
}
