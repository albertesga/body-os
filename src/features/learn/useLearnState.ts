import { api } from "../../ipc/api";
import { useLoad } from "../../shared/useLoad";

/** What the learning module can do now. */
export const useLearnState = () => useLoad(api.getLearnState);
