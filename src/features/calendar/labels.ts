import type { CalendarPause } from "../../ipc/bindings/CalendarPause";
import type { SyncNotice } from "../../ipc/bindings/SyncNotice";

export function noticeText(n: SyncNotice): string {
  switch (n.kind) {
    case "conflict":
      return `«${n.title}» cambió aquí y en el calendario: se queda como está aquí`;
    case "rejected":
      return `«${n.title}» vuelve a su sitio en el calendario. ${n.reason ?? ""}`.trim();
    case "removed":
      return n.island?.session ? `«${n.title}» se queda sin hora: la quitaste del calendario` : `«${n.title}» quitada: la borraste del calendario`;
    case "study_waits":
      return `«${n.title}» vuelve a Por colocar: la quitaste del calendario`;
    case "kept":
      return `«${n.title}» sigue en la semana, pero ya no en el calendario`;
  }
}

export const PAUSE_TEXT: Record<CalendarPause, string> = {
  calendar_missing: "El calendario donde escribe Plan OS ya no está en el Mac. Si vuelve, la sincronización sigue; si no, elige otro.",
  events_missing: "Han desaparecido muchos eventos de Plan OS a la vez. La semana no ha cambiado.",
};
