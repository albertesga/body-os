import type { DataKind } from "../../ipc/bindings/DataKind";
import type { Kind } from "../../ipc/bindings/Kind";
import type { RejectReason } from "../../ipc/bindings/RejectReason";
import { formatNumber } from "../../shared/units";

export const KIND_LABEL: Record<DataKind, string> = {
  resting_heart_rate: "Frecuencia cardíaca en reposo",
  vo2max_estimate: "VO2max estimado por el dispositivo",
  hrv: "Variabilidad de la frecuencia cardíaca (HRV)",
  body_mass: "Peso corporal",
  heart_rate: "Frecuencia cardíaca",
  steps: "Pasos",
  distance_walk_run: "Distancia caminando o corriendo",
  active_energy: "Energía activa",
  exercise_time: "Tiempo de ejercicio",
  activity: "Actividades (entrenamientos)",
  sleep: "Sueño (noches estimadas por el dispositivo)",
};

/** Kinds the user can map a column to (activities come only from activity files). */
export const MAPPABLE: Kind[] = [
  "body_mass",
  "resting_heart_rate",
  "heart_rate",
  "vo2max_estimate",
  "hrv",
  "steps",
  "distance_walk_run",
  "active_energy",
  "exercise_time",
];

/** Units the importer accepts per kind (the Rust allow-list repeats this check). */
export const UNITS: Record<Kind, string[]> = {
  resting_heart_rate: ["bpm"],
  heart_rate: ["bpm"],
  vo2max_estimate: ["ml/kg/min"],
  hrv: ["ms"],
  body_mass: ["kg", "lb", "g"],
  steps: ["count"],
  distance_walk_run: ["m", "km", "mi", "ft", "yd"],
  active_energy: ["kcal", "kj", "j"],
  exercise_time: ["min", "s", "h"],
};

export const REJECT_TEXT: Record<RejectReason, string> = {
  invalid_value: "valor que no es un número",
  invalid_timestamp: "fecha u hora no válida",
  unknown_unit: "unidad desconocida",
  out_of_range: "valor fuera de un rango plausible (posible error de unidad)",
  missing_field: "campo obligatorio vacío",
  unknown_kind: "tipo de dato no reconocido",
  no_session: "entrenamiento sin fecha de inicio",
  entity_ignored: "definición XML ignorada por seguridad",
};

/** SI value → text in the unit people read. */
export function valueText(kind: DataKind, v: number): string {
  switch (kind) {
    case "body_mass":
      return `${formatNumber(round(v, 1))} kg`;
    case "resting_heart_rate":
    case "heart_rate":
      return `${formatNumber(Math.round(v))} lpm`;
    case "vo2max_estimate":
      return `${formatNumber(round(v, 1))} ml/kg/min`;
    case "hrv":
      return `${formatNumber(round(v, 1))} ms`;
    case "steps":
      return `${formatNumber(Math.round(v))} pasos`;
    case "distance_walk_run":
      return `${formatNumber(round(v / 1000, 2))} km`;
    case "active_energy":
      return `${formatNumber(Math.round(v / 4.184))} kcal`;
    case "exercise_time":
      return `${formatNumber(Math.round(v / 60))} min`;
    case "sleep":
      return durationText(v);
    default:
      return formatNumber(v);
  }
}

export const SLEEP_NOTE = "Estimaciones del dispositivo. No diagnostican; ante problemas de sueño consulta a un profesional. El Apple Watch solo registra despertares entre fases de sueño, así que «Despierto» puede quedarse corto.";

export function durationText(s: number): string {
  const m = Math.round(s / 60);
  return m >= 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min` : `${m} min`;
}

const round = (v: number, d: number) => Math.round(v * 10 ** d) / 10 ** d;
