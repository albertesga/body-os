// The exercises of Practicar: name, what they are for and their drawing.
import type { ReactNode } from "react";

export type FormatArt = { name: string; about: string; art: ReactNode };

const solid = { fill: "currentColor", stroke: "none" };

export const FORMATS: Record<string, FormatArt> = {
  match: { name: "Emparejar", about: "Une cada término con su significado.", art: <><path d="M20 22h70M20 62h70M150 22h70M150 62h70" strokeWidth="16" /><path d="M92 22 148 62M92 62l56-40" strokeWidth="5" /></> },
  listen: { name: "Escucha y elige", about: "Reconoce la expresión de oído.", art: <path d="M90 30v24M106 18v48M122 8v68M138 22v40M154 32v20" strokeWidth="9" /> },
  dictation: { name: "Dictado", about: "Escribe la frase que oyes.", art: <><path d="M50 24v36M66 14v56M82 28v28" strokeWidth="8" /><path d="M112 58h90M112 34h60" strokeWidth="7" /></> },
  order_words: { name: "Ordena la frase", about: "Construye la frase palabra a palabra.", art: <><g {...solid}><rect x="18" y="12" width="60" height="24" /><rect x="86" y="12" width="44" height="24" /></g><path d="M18 66h200" strokeWidth="5" /><rect x="138" y="30" width="66" height="24" strokeWidth="5" transform="rotate(-9 170 42)" /></> },
  translate: { name: "Escribe la traducción", about: "Se corrige sola y admite erratas leves.", art: <><rect x="18" y="18" width="204" height="48" strokeWidth="6" /><path d="M40 32v20M56 42h60" strokeWidth="7" /></> },
  say: { name: "Dilo en inglés", about: "Di la frase entera antes de verla.", art: <><path d="M24 12h112v42H66L44 72V54H24z" {...solid} /><path d="M160 24q14 18 0 36M182 14q22 28 0 56" strokeWidth="7" /></> },
  speak: { name: "Tarea oral", about: "Prepárate, habla y compara con un modelo.", art: <><rect x="58" y="6" width="28" height="44" rx="14" {...solid} /><path d="M44 36q0 26 28 26t28-26M72 62v16" strokeWidth="6" /><path d="M132 22h84M132 42h84M132 62h50" strokeWidth="7" /></> },
  before: { name: "¿Qué fue antes?", about: "Dos hechos, una decisión rápida.", art: <><rect x="24" y="14" width="80" height="56" {...solid} /><rect x="136" y="14" width="80" height="56" strokeWidth="6" /></> },
  timeline: { name: "Línea del tiempo", about: "Coloca los hechos en orden.", art: <><path d="M14 42h212" strokeWidth="7" /><g {...solid}><circle cx="44" cy="42" r="15" /><circle cx="116" cy="42" r="15" /><circle cx="190" cy="42" r="15" /></g></> },
  century: { name: "¿En qué siglo?", about: "Sitúa el hecho en la escala.", art: <><path d="M16 56h208M16 44v24M58 48v16M100 48v16M142 48v16M184 48v16M224 44v24" strokeWidth="6" /><path d="M128 34 112 8h32z" {...solid} /></> },
  who: { name: "Pistas", about: "Adivina con las mínimas pistas.", art: <><g {...solid}><circle cx="120" cy="28" r="18" /><path d="M80 78q0-28 40-28t40 28z" /></g><path d="M178 20q14-14 24 0 6 12-12 20M190 56v1" strokeWidth="7" /></> },
  device: { name: "Caza el recurso", about: "Reconoce la técnica en un ejemplo.", art: <><path d="M20 24h200M20 44h56M172 44h48M20 64h120" strokeWidth="7" /><rect x="82" y="33" width="84" height="22" {...solid} /></> },
  true_false: { name: "Verdadero o falso", about: "Detecta la definición cambiada.", art: <><circle cx="76" cy="42" r="30" strokeWidth="6" /><path d="m62 42 11 11 20-22" strokeWidth="7" /><circle cx="164" cy="42" r="30" strokeWidth="6" /><path d="m154 32 20 20M174 32l-20 20" strokeWidth="6" /></> },
  minute: { name: "Argumento de un minuto", about: "Defiende una idea con cronómetro.", art: <><circle cx="120" cy="44" r="33" strokeWidth="7" /><path d="M120 44V26M108 5h24" strokeWidth="7" /></> },
  technique: { name: "¿Qué técnica es?", about: "Lee el ejemplo y nombra el mecanismo.", art: <><path d="M30 14h120v40H70l-22 18V54H30z" {...solid} /><path d="M182 26q14-16 26 0 6 14-14 22M194 64v1" strokeWidth="7" /></> },
  punchlines: { name: "Tres remates", about: "Una premisa, tres finales tuyos.", art: <path d="M20 18h90M20 42h130M20 66h180" strokeWidth="12" /> },
};

export function FormatDrawing({ format }: { format: string }) {
  return (
    <svg viewBox="0 0 240 84" fill="none" stroke="currentColor" strokeLinecap="square" aria-hidden="true" focusable="false">
      {FORMATS[format]?.art}
    </svg>
  );
}
