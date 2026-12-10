// Mirror of `body_os_domain::profile::limits` for instant feedback. Rust is authoritative.
export const LIMITS = {
  nameMaxChars: 60,
  ageMin: 16,
  ageMax: 100,
  heightCmMin: 100,
  heightCmMax: 250,
  weightKgMin: 30,
  weightKgMax: 300,
  waistCmMin: 40,
  waistCmMax: 200,
  sessionMinMin: 10,
  sessionMinMax: 240,
} as const;
