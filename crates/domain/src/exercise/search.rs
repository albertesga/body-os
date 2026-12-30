//! Library search and filters. Done in Rust so the UI shows results, not rules.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    EquipmentKind, Exercise, ExerciseLevel, ExerciseOrigin, FlexibilityZone, Library,
    MovementPattern, Participation, TrackingField,
};
use crate::profile::EquipmentId;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseFilters {
    pub query: Option<String>,
    pub muscle_id: Option<String>,
    /// With `muscle_id`: only exercises where it has this participation.
    pub participation: Option<Participation>,
    pub pattern: Option<MovementPattern>,
    pub equipment: Option<EquipmentKind>,
    pub level: Option<ExerciseLevel>,
    pub favorites_only: bool,
    pub custom_only: bool,
    /// Only exercises that help to gain flexibility, in any area or in this one.
    pub flexibility_only: bool,
    pub flexibility_zone: Option<FlexibilityZone>,
    /// Only exercises doable with the profile's equipment.
    pub my_equipment_only: bool,
}

pub const QUERY_MAX_CHARS: usize = 100;

/// Lowercase and without Spanish diacritics, for accent-insensitive search.
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Whether the exercise can be done with the profile's equipment (bench, rack and
/// bodyweight are assumed).
pub fn available_with(e: &Exercise, user_equipment: &[EquipmentId]) -> bool {
    let owned: HashSet<&str> = user_equipment.iter().map(|e| e.as_id()).collect();
    available(e, &owned, user_equipment.contains(&EquipmentId::FullGym))
}

/// Whether the user can add enough weight to the exercise to train maximal strength: with
/// weights or machines, or hanging it from the body on a pull-up bar or dip bars.
pub fn loadable_with(e: &Exercise, user_equipment: &[EquipmentId]) -> bool {
    use EquipmentKind::*;
    let mut gear = e.clone();
    gear.equipment.retain(|set| {
        set.iter().any(|k| {
            matches!(
                k,
                Barbell
                    | Dumbbell
                    | Kettlebell
                    | Cable
                    | Machine
                    | Smith
                    | Sled
                    | PullUpBar
                    | DipBars
            )
        })
    });
    e.tracking.contains(&TrackingField::LoadKg)
        && !gear.equipment.is_empty()
        && available_with(&gear, user_equipment)
}

fn available(e: &Exercise, owned: &HashSet<&str>, full_gym: bool) -> bool {
    full_gym
        || e.equipment.iter().any(|set| {
            set.iter().all(|k| {
                k.is_accessory() || *k == EquipmentKind::Bodyweight || owned.contains(k.as_id())
            })
        })
}

/// Ids of the visible exercises that match every filter, sorted by Spanish name.
pub fn search(
    library: &Library<'_>,
    filters: &ExerciseFilters,
    favorites: &[String],
    user_equipment: &[EquipmentId],
) -> Vec<String> {
    let query = filters
        .query
        .as_deref()
        .map(|q| normalize(q.trim()))
        .filter(|q| !q.is_empty())
        .map(|q| q.chars().take(QUERY_MAX_CHARS).collect::<String>());
    let favorites: HashSet<&str> = favorites.iter().map(String::as_str).collect();
    let owned: HashSet<&str> = user_equipment.iter().map(|e| e.as_id()).collect();
    let full_gym = user_equipment.contains(&EquipmentId::FullGym);

    let mut out: Vec<(&Exercise, String)> = library
        .all()
        .filter(|e| !e.is_hidden())
        .filter(|e| match &query {
            None => true,
            Some(q) => {
                normalize(&e.name.es).contains(q.as_str())
                    || normalize(&e.name.en).contains(q.as_str())
            }
        })
        .filter(|e| match (&filters.muscle_id, filters.participation) {
            (None, _) => true,
            (Some(m), None) => matches!(
                e.participation_of(m),
                Some(Participation::Primary | Participation::Secondary)
            ),
            (Some(m), Some(p)) => e.participation_of(m) == Some(p),
        })
        .filter(|e| {
            filters.muscle_id.is_some()
                || filters.participation.is_none()
                || e.muscles
                    .iter()
                    .any(|m| Some(m.participation) == filters.participation)
        })
        .filter(|e| filters.pattern.is_none_or(|p| e.pattern == p))
        .filter(|e| {
            filters
                .equipment
                .is_none_or(|k| e.equipment.iter().any(|s| s.contains(&k)))
        })
        .filter(|e| filters.level.is_none_or(|l| e.level == l))
        .filter(|e| !filters.favorites_only || favorites.contains(e.id.as_str()))
        .filter(|e| !filters.custom_only || e.origin == ExerciseOrigin::Custom)
        .filter(|e| match (&e.flexibility, filters.flexibility_zone) {
            (None, zone) => zone.is_none() && !filters.flexibility_only,
            (Some(m), zone) => zone.is_none_or(|z| m.zones.contains(&z)),
        })
        .filter(|e| !filters.my_equipment_only || available(e, &owned, full_gym))
        .map(|e| (e, normalize(&e.name.es)))
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.id.cmp(&b.0.id)));
    out.into_iter().map(|(e, _)| e.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::ExerciseCatalog;

    fn run(f: ExerciseFilters, eq: &[EquipmentId]) -> Vec<String> {
        let lib = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        search(&lib, &f, &["pull-up".to_string()], eq)
    }

    fn lib_ex(id: &str) -> &'static Exercise {
        use crate::exercise::ExerciseLookup;
        ExerciseCatalog::bundled().exercise(id).unwrap()
    }

    #[test]
    fn accent_insensitive_query() {
        let out = run(
            ExerciseFilters {
                query: Some("BICEPS".into()),
                ..Default::default()
            },
            &[],
        );
        assert!(!out.is_empty());
        assert!(out.iter().all(|id| {
            let e = lib_ex(id);
            normalize(&e.name.es).contains("biceps") || normalize(&e.name.en).contains("biceps")
        }));
        let es = run(
            ExerciseFilters {
                query: Some("sentadilla bulgara".into()),
                ..Default::default()
            },
            &[],
        );
        assert_eq!(es, ["bulgarian-split-squat", "smith-bulgarian-split-squat"]);
    }

    #[test]
    fn flexibility_filters() {
        let all = run(
            ExerciseFilters {
                flexibility_only: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(all.len(), 44);
        let hamstrings = run(
            ExerciseFilters {
                flexibility_zone: Some(FlexibilityZone::Hamstrings),
                ..Default::default()
            },
            &[],
        );
        for id in ["dumbbell-romanian-deadlift", "seated-forward-fold"] {
            assert!(hamstrings.contains(&id.to_string()), "{id}");
        }
        assert!(!hamstrings.contains(&"cat-cow".to_string()));
        assert!(!all.contains(&"barbell-bench-press".to_string()));
    }

    #[test]
    fn combined_filters() {
        let out = run(
            ExerciseFilters {
                muscle_id: Some("quadriceps".into()),
                participation: Some(Participation::Primary),
                equipment: Some(EquipmentKind::Kettlebell),
                ..Default::default()
            },
            &[],
        );
        assert!(out.contains(&"goblet-squat".to_string()));
        assert!(out.contains(&"kettlebell-front-squat".to_string()));
        for id in &out {
            let e = lib_ex(id);
            assert_eq!(
                e.participation_of("quadriceps"),
                Some(Participation::Primary)
            );
            assert!(e
                .equipment
                .iter()
                .any(|s| s.contains(&EquipmentKind::Kettlebell)));
        }
    }

    #[test]
    fn only_my_equipment() {
        let out = run(
            ExerciseFilters {
                my_equipment_only: true,
                ..Default::default()
            },
            &[EquipmentId::Dumbbell, EquipmentId::Bodyweight],
        );
        assert!(
            out.contains(&"dumbbell-bench-press".to_string()),
            "bench is an accessory"
        );
        assert!(out.contains(&"push-up".to_string()));
        assert!(out.contains(&"goblet-squat".to_string()));
        for id in &out {
            let e = lib_ex(id);
            assert!(
                e.equipment.iter().any(|s| s.iter().all(|k| matches!(
                    k,
                    EquipmentKind::Dumbbell
                        | EquipmentKind::Bodyweight
                        | EquipmentKind::Bench
                        | EquipmentKind::Rack
                ))),
                "{id}"
            );
        }
        assert!(!out.contains(&"barbell-back-squat".to_string()));
        let all = run(
            ExerciseFilters {
                my_equipment_only: true,
                ..Default::default()
            },
            &[EquipmentId::FullGym],
        );
        assert_eq!(all.len(), run(ExerciseFilters::default(), &[]).len());
    }

    #[test]
    fn favorites_and_no_results() {
        assert_eq!(
            run(
                ExerciseFilters {
                    favorites_only: true,
                    ..Default::default()
                },
                &[]
            ),
            vec!["pull-up".to_string()]
        );
        assert!(run(
            ExerciseFilters {
                query: Some("zzzz".into()),
                ..Default::default()
            },
            &[]
        )
        .is_empty());
        assert!(run(
            ExerciseFilters {
                custom_only: true,
                ..Default::default()
            },
            &[]
        )
        .is_empty());
    }
}
