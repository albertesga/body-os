//! Routine items with the dose to gain flexibility. A routine added from the flexibility
//! guide keeps no link to it: an item belongs to that dose while its amounts are the ones the
//! guide gave, and goes back to the general rules once the user changes them.

use super::prescribe::{basis, HEURISTIC};
use super::{estimated_duration_s, ItemPrescription, RoutineItem, WORK_PER_SET_S};
use crate::exercise::{
    flexibility_dose, Exercise, ExerciseLookup, FlexibilityDose, FlexibilityRole, TrackingField,
};

/// How the strength exercises of a flexibility routine are done; the UI shows the reserve.
const LOAD: &str = "Baja en 3 segundos, con todo el recorrido que controles";

fn dose_for(e: &Exercise) -> Option<FlexibilityDose> {
    Some(flexibility_dose(e.flexibility.as_ref()?.role))
}

/// One exercise with the dose to gain flexibility, if it is marked for it.
pub fn flexibility_item(e: &Exercise) -> Option<RoutineItem> {
    let dose = dose_for(e)?;
    Some(RoutineItem {
        exercise_id: e.id.clone(),
        slot: None,
        proposed: false,
        sets: dose.sets.min,
        reps: dose.reps,
        duration_s: dose.duration_s,
        rir_target: dose.rir.filter(|_| e.is_strength()).map(|r| r.max),
        rest_s: dose.rest_s,
        load_intent: (dose.role == FlexibilityRole::Strength).then(|| LOAD.to_string()),
    })
}

fn has_flexibility_dose(item: &RoutineItem, e: &Exercise) -> bool {
    flexibility_item(e).is_some_and(|f| {
        item.slot.is_none()
            && item.reps == f.reps
            && item.duration_s == f.duration_s
            && item.load_intent == f.load_intent
    })
}

/// Where the amounts of an item with the flexibility dose come from; `None` for any other.
pub fn flexibility_prescription(item: &RoutineItem, e: &Exercise) -> Option<ItemPrescription> {
    if !has_flexibility_dose(item, e) {
        return None;
    }
    let fresh = flexibility_item(e)?;
    let dose = dose_for(e)?;
    let mut bases = dose.bases;
    bases.retain(|b| b.field != "rir" || fresh.rir_target.is_some());
    for b in &mut bases {
        if b.field == "rir" {
            b.field = "rir_target".into();
        }
    }
    bases.push(basis("rest_s", HEURISTIC, false));
    let mut notes = vec!["Valores orientativos y editables.".to_string()];
    notes.extend(dose.notes);
    Some(ItemPrescription {
        sets: fresh.sets,
        reps: fresh.reps,
        duration_s: fresh.duration_s,
        rir_target: fresh.rir_target,
        rest_s: fresh.rest_s,
        load_intent: fresh.load_intent,
        bases,
        notes,
    })
}

/// `estimated_duration_s` plus the second side of the items with the flexibility dose: held
/// stretches and slow repetitions take twice as long when done on each side.
pub fn session_duration_s(items: &[RoutineItem], library: &dyn ExerciseLookup) -> u32 {
    let other_side: u32 = items
        .iter()
        .filter(|i| {
            library.exercise(&i.exercise_id).is_some_and(|e| {
                e.tracking.contains(&TrackingField::Side) && has_flexibility_dose(i, e)
            })
        })
        .map(|i| i.sets * i.duration_s.map_or(WORK_PER_SET_S, |d| d.max))
        .sum();
    estimated_duration_s(items) + other_side
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{ExerciseCatalog, ValueRange};

    fn exercise(id: &str) -> &'static Exercise {
        ExerciseCatalog::bundled().exercise(id).unwrap()
    }

    #[test]
    fn the_bases_are_the_ones_of_the_flexibility_dose() {
        let hold = exercise("elevated-hamstring-stretch");
        let p = flexibility_prescription(&flexibility_item(hold).unwrap(), hold).unwrap();
        assert!(p.bases.iter().any(|b| b.text.contains("Ingram")));
        assert!(!p.bases.iter().any(|b| b.text.contains("ACSM")));
        assert!(!p.bases.iter().any(|b| b.field.starts_with("rir")));

        let lift = exercise("dumbbell-romanian-deadlift");
        let p = flexibility_prescription(&flexibility_item(lift).unwrap(), lift).unwrap();
        assert!(p.bases.iter().any(|b| b.text.contains("Rosenfeldt")));
        assert!(p.bases.iter().any(|b| b.field == "rir_target"));
    }

    #[test]
    fn an_edited_or_unmarked_item_follows_the_general_rules() {
        let lift = exercise("dumbbell-romanian-deadlift");
        let mut item = flexibility_item(lift).unwrap();
        item.sets = 2;
        assert!(flexibility_prescription(&item, lift).is_some());
        item.reps = Some(ValueRange { min: 6, max: 12 });
        assert!(flexibility_prescription(&item, lift).is_none());
        assert!(flexibility_item(exercise("barbell-bench-press")).is_none());
    }

    #[test]
    fn the_second_side_counts_only_with_the_flexibility_dose() {
        let one_side = exercise("elevated-hamstring-stretch");
        assert!(one_side.tracking.contains(&TrackingField::Side));
        let mut items = vec![flexibility_item(one_side).unwrap()];
        let plain = estimated_duration_s(&items);
        let catalog = ExerciseCatalog::bundled();
        assert_eq!(session_duration_s(&items, catalog), plain + 3 * 60);
        items[0].duration_s = Some(ValueRange { min: 30, max: 30 });
        assert_eq!(
            session_duration_s(&items, catalog),
            estimated_duration_s(&items)
        );
        let both = vec![flexibility_item(exercise("cat-cow")).unwrap()];
        assert_eq!(
            session_duration_s(&both, catalog),
            estimated_duration_s(&both)
        );
    }
}
