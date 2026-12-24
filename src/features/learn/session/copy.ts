import type { Phase } from "../../../ipc/bindings/learn/Phase";
import type { Step } from "../../../ipc/bindings/learn/Step";

export const PHASE: Record<Phase, string> = { meet: "Conoce", recognise: "Reconoce", recall: "Recuerda", use: "Usa" };

/** What the user has to do in a step. */
export function stepTitle(step: Step, domainId: string): string {
  const english = domainId === "english";
  switch (step.format) {
    case "card":
      return "Tarjeta nueva";
    case "match":
      return "Une cada pareja";
    case "listen":
      return "Escucha y elige qué significa";
    case "dictation":
      return "Escribe lo que oyes";
    case "order_words":
      return "Ordena la frase en inglés";
    case "translate":
      if (step.target === "meaning") return "¿Qué significa en español?";
      return english ? "¿Cómo se dice en inglés?" : "¿Qué término es?";
    case "century":
      return "¿En qué siglo?";
    case "who":
      return "¿De quién o de qué se trata?";
    case "before":
      return "¿Qué fue antes?";
    case "timeline":
      return "Ordena del más antiguo al más reciente";
    case "device":
      return "¿Qué recurso es?";
    case "technique":
      return "¿Qué técnica es?";
    case "true_false":
      return "¿Verdadero o falso?";
    case "choice":
      if (step.target === null) return "Elige la respuesta";
      if (step.target === "term") return "¿A qué corresponde?";
      return english ? "¿Qué significa?" : "¿Cuál es su definición?";
    case "gap":
      return "Completa la frase";
    case "fix":
      return "Escríbelo bien";
    case "recall":
      return "Responde de memoria";
    case "say":
      return "Dilo en inglés";
    case "speak":
      return "Tarea oral";
    case "minute":
      return "Defiende esta idea en un minuto";
    case "punchlines":
      return "Escribe tres remates";
    case "sentence":
      return english ? "Escribe dos frases tuyas" : "Pon dos ejemplos tuyos";
  }
}

/** Name of each own text of a production. */
export function productionLabel(step: Step, domainId: string): string {
  if (step.format === "punchlines") return "Remate";
  return domainId === "english" ? "Frase" : "Ejemplo";
}

export function mmss(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Moves the element at `from` one place up (-1) or down (+1). */
export function move<T>(list: T[], from: number, step: -1 | 1): T[] {
  const to = from + step;
  if (to < 0 || to >= list.length) return list;
  const next = [...list];
  [next[from], next[to]] = [next[to]!, next[from]!];
  return next;
}
