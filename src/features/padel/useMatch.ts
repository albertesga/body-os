import { useCallback } from "react";
import { api } from "../../ipc/api";
import { useLoad } from "../../shared/useLoad";

/** The match of an entry of the calendar; `null` when there is none to ask for. */
export const useMatch = (entryId: number | undefined, today: string) =>
  useLoad(useCallback(() => (entryId === undefined ? Promise.resolve(null) : api.getPadelMatch(entryId, today)), [entryId, today]));
