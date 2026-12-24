import type { EvidenceStrength } from "../../../ipc/bindings/learn/EvidenceStrength";
import type { MethodInteraction } from "../../../ipc/bindings/learn/MethodInteraction";
import type { ReferenceVerification } from "../../../ipc/bindings/learn/ReferenceVerification";

/** How well a method is supported. A habit is never presented as science. */
export const SUPPORT: Record<EvidenceStrength, { label: string; about: string }> = {
  strong: { label: "Respaldo sólido", about: "Lo apoyan varias revisiones de estudios." },
  moderate: { label: "Respaldo moderado", about: "Hay estudios a favor, con límites en los materiales o en quién participó." },
  limited: { label: "Poco respaldo", about: "Hay pocos estudios, o aún sin comprobar." },
  practical_heuristic: { label: "Costumbre práctica", about: "Es una forma razonable de practicar, sin estudios propios que la avalen." },
  experimental: { label: "En pruebas", about: "Aún no se sabe si funciona." },
};

export const VERIFICATION: Record<ReferenceVerification, string> = {
  verified: "Comprobado",
  metadata_only: "Solo se ha comprobado que existe, no lo que dice",
  unverified: "Sin comprobar",
};

/** What the user does in the exercise. */
export const TASK: Record<MethodInteraction, string> = {
  recall: "Recordar",
  cloze: "Completar",
  choice: "Elegir",
  ordering: "Ordenar",
  structured: "Escribir",
  multi_response: "Escribir varias",
  oral: "Hablar",
  log: "Anotar",
};
