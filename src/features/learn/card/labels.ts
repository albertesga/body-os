import type { KnowledgeState } from "../../../ipc/bindings/learn/KnowledgeState";
import type { RelationType } from "../../../ipc/bindings/learn/RelationType";

/** How a card relates to another, from each of the two. */
export const RELATION: Record<RelationType, { out: string; in: string }> = {
  related_to: { out: "Tiene que ver con", in: "Tiene que ver con" },
  part_of: { out: "Es parte de", in: "Contiene" },
  influenced_by: { out: "Está influida por", in: "Influyó en" },
  example_of: { out: "Es un ejemplo de", in: "Tiene como ejemplo" },
  opposite_of: { out: "Es lo contrario de", in: "Es lo contrario de" },
  occurred_before: { out: "Ocurrió antes que", in: "Ocurrió después de" },
  caused_by: { out: "Fue causada por", in: "Causó" },
  derived_from: { out: "Viene de", in: "Dio lugar a" },
  used_in: { out: "Se usa en", in: "Usa" },
  associated_with: { out: "Se asocia con", in: "Se asocia con" },
};
export const RELATIONS = Object.keys(RELATION) as RelationType[];

/** What a question checks. */
export const ASKS: Record<KnowledgeState, string> = {
  recognition: "Reconocerla",
  meaning_recall: "Recordar qué significa",
  form_recall: "Recordar cómo se dice",
  contextual_use: "Usarla en su contexto",
  written_production: "Escribir con ella",
  spoken_production: "Hablar con ella",
  delayed_application: "Usarla en la vida real",
};

/** Where a card was used. */
export const USE: Record<string, string> = {
  personal: "En mi vida",
  real_world: "En el trabajo o en la calle",
  speaking: "Hablando",
  writing: "Escribiendo",
  other: "Otra cosa",
};
