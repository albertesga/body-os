// Search filters and order shared by the library and the exercise pickers.
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseFilters } from "../../ipc/bindings/ExerciseFilters";

export const NO_FILTERS: ExerciseFilters = {
  query: null,
  muscle_id: null,
  participation: null,
  pattern: null,
  equipment: null,
  level: null,
  favorites_only: false,
  custom_only: false,
  flexibility_only: false,
  flexibility_zone: null,
  my_equipment_only: false,
};

const KIND_ORDER: Exercise["prescription_kind"][] = ["compound-free", "compound", "isolation", "isometric", "plyometric", "mobility"];

/** Basics first: free-weight compounds, other compounds, isolation, holds, jumps and mobility. */
export const basicsFirst = (a: Exercise, b: Exercise) => KIND_ORDER.indexOf(a.prescription_kind) - KIND_ORDER.indexOf(b.prescription_kind);
