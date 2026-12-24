import { useEffect } from "react";
import { api } from "../../ipc/api";
import { useLoad } from "../../shared/useLoad";

const ASK_AGAIN_MS = 1500;

/** What the food module can do now. While its foods are being prepared it asks again. */
export function useFoodState() {
  const food = useLoad(api.getFoodState);
  const { data, reload } = food;
  const waiting = data?.data === "preparing" && (data.status === "ready" || data.status === "needs_setup");
  useEffect(() => {
    if (!waiting) return;
    const t = setInterval(reload, ASK_AGAIN_MS);
    return () => clearInterval(t);
  }, [waiting, reload]);
  return food;
}
