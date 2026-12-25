import { useEffect, useState } from "react";
import { api } from "../ipc/api";

/** Whether internet videos are on. Off while it is not known. */
export function useOnlineVideos(): boolean {
  const [on, setOn] = useState(false);
  useEffect(() => {
    let live = true;
    api.getAppPreferences().then(
      (p) => live && setOn(p.online_videos),
      () => {},
    );
    return () => {
      live = false;
    };
  }, []);
  return on;
}
