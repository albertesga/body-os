//! Training guides: what matters most for a purpose (padel, muscle, strength, longevity,
//! flexibility)
//! and ready-made routines the user can add to their own. The content is versioned in
//! `data/guides/guides.json`; doses come from the same rules as every other routine.
//!
//! An idea without `sources` is professional practice and the UI labels it so. The doses may
//! only be lowered here (one set and little rest to warm up, two sets of each jump):
//! criterion of the product. The routines to gain flexibility take the doses of
//! `exercise::flexibility_dose` instead, whatever the user's goal.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::exercise::{
    available_with, flexibility_dose, loadable_with, Exercise, ExerciseCatalog, ExerciseLookup,
    FlexibilityRole, Library, TrackingField,
};
use crate::plan::{
    effective_goal, estimated_duration_s, item_prescription, max_level, role_without_slot,
    RoutineItem, SlotRole, ADULT_AGE, MAX_ITEMS, NAME_MAX_CHARS, WORK_PER_SET_S,
};
use crate::profile::{EquipmentId, GoalId, TrainingExperience};

const GUIDES_JSON: &str = include_str!("../../../data/guides/guides.json");

/// Where an idea comes from, with what that source does not say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct GuideSource {
    pub id: String,
    pub label: String,
    pub citation: String,
    pub doi: String,
    pub limits: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Audience {
    Adults,
    Minors,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct IdeaDef {
    title: String,
    text: String,
    sources: Vec<String>,
    /// Adults and minors (under 18) have different recommendations.
    only_for: Option<Audience>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemDef {
    why: String,
    /// Exercises in order of preference: the first one the user can do is taken.
    options: Vec<String>,
    /// Fewer sets and less rest than the usual dose, for example to warm up.
    sets: Option<u32>,
    rest_s: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoutineDef {
    id: String,
    name: String,
    summary: String,
    when: String,
    goal: GoalId,
    /// Doses to gain flexibility: every option has to be marked for it.
    #[serde(default)]
    flexibility: bool,
    items: Vec<ItemDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct GuideDef {
    id: String,
    title: String,
    summary: String,
    art: String,
    warnings: Vec<String>,
    ideas: Vec<IdeaDef>,
    routines: Vec<RoutineDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideCatalog {
    pub version: u32,
    pub sources: Vec<GuideSource>,
    guides: Vec<GuideDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GuideIdea {
    pub title: String,
    pub text: String,
    /// Ids of its sources; empty = professional practice, without a verified source.
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GuideItem {
    pub item: RoutineItem,
    /// What the exercise is for, in a few words.
    pub why: String,
}

/// A routine of a guide with the exercises and doses for this user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GuideRoutine {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub when: String,
    pub goal: GoalId,
    pub duration_s: u32,
    pub items: Vec<GuideItem>,
    /// The strength table needs weight that this user cannot add: general doses instead.
    pub light: bool,
    /// Exercises left out: nothing in their place fits the user's equipment and level.
    pub missing: Vec<String>,
    /// The user already has an active routine with this name.
    pub added: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrainingGuide {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// Exercise whose illustration represents the guide.
    pub art: String,
    /// When to stop and when to ask a professional: always visible.
    pub warnings: Vec<String>,
    pub ideas: Vec<GuideIdea>,
    pub routines: Vec<GuideRoutine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrainingGuides {
    pub guides: Vec<TrainingGuide>,
    pub sources: Vec<GuideSource>,
}

/// What a guide needs to know about the user.
pub struct GuideContext<'a> {
    pub library: &'a Library<'a>,
    pub equipment: &'a [EquipmentId],
    pub experience: TrainingExperience,
    pub age_years: u8,
    /// Names of the active routines.
    pub routine_names: &'a [String],
}

/// How the strength exercises of a flexibility routine are done; the UI shows the reserve.
const FLEXIBILITY_LOAD: &str = "Baja en 3 segundos, con todo el recorrido que controles";

/// One exercise with the dose to gain flexibility, if it is marked for it.
fn flexibility_item(e: &Exercise) -> Option<RoutineItem> {
    let role = e.flexibility.as_ref()?.role;
    let dose = flexibility_dose(role);
    Some(RoutineItem {
        exercise_id: e.id.clone(),
        slot: None,
        proposed: false,
        sets: dose.sets.min,
        reps: dose.reps,
        duration_s: dose.duration_s,
        rir_target: dose.rir.filter(|_| e.is_strength()).map(|r| r.max),
        rest_s: dose.rest_s,
        load_intent: (role == FlexibilityRole::Strength).then(|| FLEXIBILITY_LOAD.to_string()),
    })
}

impl GuideContext<'_> {
    fn fits_level(&self, e: &Exercise) -> bool {
        !e.is_hidden() && e.level <= max_level(self.experience)
    }

    fn has(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.routine_names
            .iter()
            .any(|n| n.trim().to_lowercase() == name)
    }

    fn routine(&self, def: &RoutineDef) -> GuideRoutine {
        let (goal, _) = effective_goal(def.goal, self.age_years);
        let mut used: HashSet<&str> = HashSet::new();
        let mut items = Vec::new();
        let mut missing = Vec::new();
        let mut light = false;
        let mut other_side_s = 0;
        for d in &def.items {
            let mut options = d
                .options
                .iter()
                .filter_map(|id| self.library.exercise(id))
                .filter(|e| self.fits_level(e) && !used.contains(e.id.as_str()));
            let first = options.clone().next();
            let Some(e) = options.find(|e| available_with(e, self.equipment)) else {
                missing.extend(first.map(|e| e.id.clone()).or(d.options.first().cloned()));
                continue;
            };
            used.insert(&e.id);
            // ≥80 % 1RM and few repetitions make no sense without enough weight.
            let too_light = goal == GoalId::Strength
                && role_without_slot(e) == SlotRole::Main
                && !loadable_with(e, self.equipment);
            light |= too_light;
            let dose = if too_light {
                GoalId::HealthLongevity
            } else {
                goal
            };
            let special = if def.flexibility {
                flexibility_item(e)
            } else {
                None
            };
            let mut item = special.unwrap_or_else(|| {
                item_prescription(dose, e, role_without_slot(e)).into_item(&e.id, None, false)
            });
            item.sets = d.sets.map_or(item.sets, |s| s.min(item.sets));
            item.rest_s = d.rest_s.map_or(item.rest_s, |s| s.min(item.rest_s));
            // Held stretches and slow repetitions take twice as long when done on each side.
            if def.flexibility && e.tracking.contains(&TrackingField::Side) {
                other_side_s += item.sets * item.duration_s.map_or(WORK_PER_SET_S, |d| d.max);
            }
            items.push(GuideItem {
                item,
                why: d.why.clone(),
            });
        }
        let plain: Vec<RoutineItem> = items.iter().map(|i| i.item.clone()).collect();
        GuideRoutine {
            id: def.id.clone(),
            name: def.name.clone(),
            summary: def.summary.clone(),
            when: def.when.clone(),
            goal,
            duration_s: estimated_duration_s(&plain) + other_side_s,
            items,
            light,
            missing,
            added: self.has(&def.name),
        }
    }

    fn guide(&self, def: &GuideDef) -> TrainingGuide {
        let mut warnings = def.warnings.clone();
        for r in &def.routines {
            for note in effective_goal(r.goal, self.age_years).1 {
                if !warnings.contains(&note) {
                    warnings.push(note);
                }
            }
        }
        let audience = if self.age_years >= ADULT_AGE {
            Audience::Adults
        } else {
            Audience::Minors
        };
        TrainingGuide {
            id: def.id.clone(),
            title: def.title.clone(),
            summary: def.summary.clone(),
            art: def.art.clone(),
            warnings,
            ideas: def
                .ideas
                .iter()
                .filter(|i| i.only_for.is_none_or(|a| a == audience))
                .map(|i| GuideIdea {
                    title: i.title.clone(),
                    text: i.text.clone(),
                    sources: i.sources.clone(),
                })
                .collect(),
            routines: def.routines.iter().map(|r| self.routine(r)).collect(),
        }
    }
}

impl GuideCatalog {
    pub fn from_json(json: &str, exercises: &ExerciseCatalog) -> Result<Self, String> {
        let c: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        c.check(exercises)?;
        Ok(c)
    }

    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<GuideCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(GUIDES_JSON, ExerciseCatalog::bundled())
                .expect("bundled guides are valid")
        })
    }

    fn check(&self, exercises: &ExerciseCatalog) -> Result<(), String> {
        let exists = |id: &str| {
            exercises
                .exercise(id)
                .map(|_| ())
                .ok_or(format!("unknown exercise {id}"))
        };
        let filled = |what: &str, text: &str| {
            if text.trim().is_empty() {
                Err(format!("empty {what}"))
            } else {
                Ok(())
            }
        };
        let mut ids: HashSet<&str> = HashSet::new();
        let mut names: HashSet<&str> = HashSet::new();
        let sources: HashSet<&str> = self.sources.iter().map(|s| s.id.as_str()).collect();
        for s in &self.sources {
            for text in [&s.label, &s.citation, &s.doi, &s.limits] {
                filled(&s.id, text)?;
            }
        }
        for g in &self.guides {
            if !ids.insert(&g.id) {
                return Err(format!("repeated id {}", g.id));
            }
            exists(&g.art)?;
            for text in [&g.title, &g.summary] {
                filled(&g.id, text)?;
            }
            if g.warnings.is_empty() || g.ideas.is_empty() || g.routines.is_empty() {
                return Err(format!("{} needs warnings, ideas and routines", g.id));
            }
            for i in &g.ideas {
                filled(&g.id, &i.title)?;
                filled(&g.id, &i.text)?;
                if let Some(s) = i.sources.iter().find(|s| !sources.contains(s.as_str())) {
                    return Err(format!("unknown source {s}"));
                }
            }
            for r in &g.routines {
                if !ids.insert(&r.id) || !names.insert(&r.name) {
                    return Err(format!("repeated routine {}", r.id));
                }
                if r.name.chars().count() > NAME_MAX_CHARS || r.items.len() > MAX_ITEMS {
                    return Err(format!("{} is too long", r.id));
                }
                for text in [&r.name, &r.summary, &r.when] {
                    filled(&r.id, text)?;
                }
                for i in &r.items {
                    filled(&r.id, &i.why)?;
                    if i.options.is_empty() || i.sets == Some(0) {
                        return Err(format!("{}: item without exercise or sets", r.id));
                    }
                    i.options.iter().try_for_each(|o| exists(o))?;
                    let marked = |o: &String| {
                        exercises
                            .exercise(o)
                            .is_some_and(|e| e.flexibility.is_some())
                    };
                    if r.flexibility && !i.options.iter().all(marked) {
                        return Err(format!("{}: exercise without flexibility mark", r.id));
                    }
                }
            }
        }
        Ok(())
    }

    /// Every guide with its routines fitted to the user.
    pub fn guides_for(&self, ctx: &GuideContext<'_>) -> TrainingGuides {
        TrainingGuides {
            guides: self.guides.iter().map(|g| ctx.guide(g)).collect(),
            sources: self.sources.clone(),
        }
    }

    /// One routine of a guide fitted to the user.
    pub fn routine_for(
        &self,
        guide_id: &str,
        routine_id: &str,
        ctx: &GuideContext<'_>,
    ) -> Option<GuideRoutine> {
        self.guides
            .iter()
            .find(|g| g.id == guide_id)?
            .routines
            .iter()
            .find(|r| r.id == routine_id)
            .map(|r| ctx.routine(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{Participation, PrescriptionKind};
    use crate::plan::validate_items;

    const GYM: &[EquipmentId] = &[EquipmentId::FullGym];

    fn guides(
        equipment: &[EquipmentId],
        experience: TrainingExperience,
        age_years: u8,
        names: &[&str],
    ) -> TrainingGuides {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let library = Library {
            catalog: ExerciseCatalog::bundled(),
            custom: &[],
        };
        GuideCatalog::bundled().guides_for(&GuideContext {
            library: &library,
            equipment,
            experience,
            age_years,
            routine_names: &names,
        })
    }

    fn routine<'a>(g: &'a TrainingGuides, id: &str) -> &'a GuideRoutine {
        g.guides
            .iter()
            .flat_map(|g| &g.routines)
            .find(|r| r.id == id)
            .unwrap()
    }

    fn ids(r: &GuideRoutine) -> Vec<&str> {
        r.items
            .iter()
            .map(|i| i.item.exercise_id.as_str())
            .collect()
    }

    #[test]
    fn the_five_guides_are_ready_to_use() {
        let all = guides(GYM, TrainingExperience::Intermediate, 35, &[]);
        let names: Vec<&str> = all.guides.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(
            names,
            ["padel", "muscle", "strength", "longevity", "flexibility"]
        );
        for g in &all.guides {
            assert!(!g.warnings.is_empty(), "{}", g.id);
            for i in &g.ideas {
                assert!(i.text.chars().count() <= 200, "{}: {}", g.id, i.title);
            }
        }
        let used: HashSet<&str> = all
            .guides
            .iter()
            .flat_map(|g| &g.ideas)
            .flat_map(|i| i.sources.iter().map(String::as_str))
            .collect();
        for s in &all.sources {
            assert!(s.doi.starts_with("10."), "{}", s.id);
            assert!(used.contains(s.id.as_str()), "{} is not used", s.id);
        }
    }

    #[test]
    fn a_gym_leaves_nothing_out_and_every_routine_can_be_saved() {
        for level in [TrainingExperience::Beginner, TrainingExperience::Advanced] {
            let all = guides(GYM, level, 35, &[]);
            for r in all.guides.iter().flat_map(|g| &g.routines) {
                assert_eq!(r.missing, Vec::<String>::new(), "{}", r.id);
                let items = r.items.iter().map(|i| i.item.clone()).collect();
                assert!(
                    validate_items(items, &[], ExerciseCatalog::bundled()).is_ok(),
                    "{}",
                    r.id
                );
            }
        }
    }

    #[test]
    fn without_equipment_there_is_still_a_session_and_it_says_what_is_missing() {
        let all = guides(&[], TrainingExperience::None, 35, &[]);
        for r in all.guides.iter().flat_map(|g| &g.routines) {
            assert!(r.items.len() >= 3, "{}: {:?}", r.id, ids(r));
        }
        let padel = routine(&all, "padel-strength");
        assert!(ids(padel).contains(&"split-squat"));
        assert_eq!(padel.missing, ["one-arm-dumbbell-row", "wrist-extension"]);
    }

    #[test]
    fn strength_without_weights_uses_general_doses_and_says_so() {
        let bands = guides(
            &[EquipmentId::Band],
            TrainingExperience::Intermediate,
            35,
            &[],
        );
        for id in ["strength-a", "strength-b"] {
            let r = routine(&bands, id);
            assert!(r.light, "{id}");
            for i in &r.items {
                assert_ne!(i.item.load_intent.as_deref(), Some("≥80 % 1RM"));
                assert_ne!(i.item.reps.map(|r| r.max), Some(6));
            }
        }
        // Weight can be added to a pull-up.
        let bar = guides(
            &[EquipmentId::PullUpBar, EquipmentId::Dumbbell],
            TrainingExperience::Advanced,
            35,
            &[],
        );
        let b = routine(&bar, "strength-b");
        assert!(!b.light);
        assert!(ids(b).contains(&"pull-up"));
        assert!(!routine(&bands, "longevity-strength").light);
    }

    #[test]
    fn every_padel_exercise_says_how_to_do_it_well() {
        let padel = GuideCatalog::bundled()
            .guides
            .iter()
            .find(|g| g.id == "padel")
            .unwrap();
        for id in padel
            .routines
            .iter()
            .flat_map(|r| &r.items)
            .flat_map(|i| &i.options)
        {
            let e = ExerciseCatalog::bundled().exercise(id).unwrap();
            assert!(e.coaching.is_some(), "{id}: sin errores típicos");
            assert!(e.tutorial.is_some(), "{id}: sin tutorial");
        }
    }

    /// The first thing a guide says is how to do each exercise: with a gym, all of them can
    /// be watched.
    #[test]
    fn a_gym_routine_can_be_watched() {
        for level in [TrainingExperience::Beginner, TrainingExperience::Advanced] {
            let all = guides(GYM, level, 35, &[]);
            let without: Vec<&str> = all
                .guides
                .iter()
                .flat_map(|g| &g.routines)
                .flat_map(ids)
                .filter(|id| {
                    let e = ExerciseCatalog::bundled().exercise(id).unwrap();
                    e.tutorial.is_none() && e.clip.is_none()
                })
                .collect();
            assert!(without.is_empty(), "{without:?}");
        }
    }

    #[test]
    fn exercises_follow_equipment_and_level() {
        let home = guides(
            &[EquipmentId::Dumbbell],
            TrainingExperience::Beginner,
            35,
            &[],
        );
        assert_eq!(
            ids(routine(&home, "strength-a")),
            [
                "goblet-squat",
                "dumbbell-bench-press",
                "one-arm-dumbbell-row",
                "front-plank"
            ]
        );
        let gym = guides(GYM, TrainingExperience::Advanced, 35, &[]);
        assert_eq!(ids(routine(&gym, "strength-b"))[0], "conventional-deadlift");
    }

    #[test]
    fn doses_come_from_the_goal_and_only_go_down() {
        let all = guides(GYM, TrainingExperience::Intermediate, 35, &[]);
        let squat = &routine(&all, "strength-a").items[0].item;
        assert_eq!(squat.load_intent.as_deref(), Some("≥80 % 1RM"));
        assert_eq!(squat.reps.map(|r| (r.min, r.max)), Some((3, 6)));
        assert!(routine(&all, "padel-warm-up")
            .items
            .iter()
            .all(|i| i.item.sets == 1 && i.item.rest_s == 15));
        // Few contacts: repetitions × sets of all the jumps of the session.
        let jumps: u32 = routine(&all, "padel-jumps")
            .items
            .iter()
            .filter_map(|i| i.item.reps.map(|r| r.max * i.item.sets))
            .sum();
        assert!(jumps <= 80, "{jumps}");
    }

    /// Two days a week of each muscle routine reach the ≥10 weekly sets of ACSM 2026
    /// (counting only the main muscle) for the big groups.
    #[test]
    fn the_muscle_guide_reaches_ten_weekly_sets() {
        let all = guides(GYM, TrainingExperience::Intermediate, 35, &[]);
        for muscle in [
            "pectoralis-major",
            "latissimus-dorsi",
            "quadriceps",
            "hamstrings",
        ] {
            let weekly: u32 = ["muscle-upper", "muscle-lower"]
                .iter()
                .flat_map(|r| &routine(&all, r).items)
                .filter(|i| {
                    let e = ExerciseCatalog::bundled()
                        .exercise(&i.item.exercise_id)
                        .unwrap();
                    e.muscles
                        .iter()
                        .any(|m| m.muscle_id == muscle && m.participation == Participation::Primary)
                })
                .map(|i| i.item.sets * 2)
                .sum();
            assert!(weekly >= 10, "{muscle}: {weekly}");
        }
    }

    #[test]
    fn flexibility_routines_have_their_own_doses_for_any_goal() {
        let all = guides(GYM, TrainingExperience::Intermediate, 35, &[]);
        let strength = routine(&all, "flexibility-strength");
        let rdl = &strength.items[0].item;
        assert_eq!(rdl.exercise_id, "dumbbell-romanian-deadlift");
        assert_eq!(
            (rdl.sets, rdl.reps.map(|r| (r.min, r.max))),
            (3, Some((8, 8)))
        );
        assert_eq!(rdl.rir_target, Some(3));
        assert!(rdl.load_intent.as_ref().unwrap().contains("3 segundos"));
        let hamstrings = &routine(&all, "flexibility-stretch").items[0].item;
        assert_eq!(hamstrings.sets, 3);
        assert_eq!(
            hamstrings.duration_s.map(|d| (d.min, d.max)),
            Some((45, 60))
        );
        assert_eq!(hamstrings.rir_target, None);
        for id in [
            "flexibility-strength",
            "flexibility-stretch",
            "flexibility-rotation",
        ] {
            let r = routine(&all, id);
            assert!(!ids(r).contains(&"jefferson-curl"), "{id}");
            assert!(r.duration_s <= 45 * 60, "{id}: {} s", r.duration_s);
        }
    }

    /// Beyond 4 minutes per muscle and session no clear extra gain is seen (Ingram 2025).
    #[test]
    fn no_muscle_is_stretched_for_more_than_four_minutes() {
        let all = guides(GYM, TrainingExperience::Advanced, 35, &[]);
        let r = routine(&all, "flexibility-stretch");
        let mut per_muscle: std::collections::HashMap<&str, u32> = Default::default();
        for i in &r.items {
            let e = ExerciseCatalog::bundled()
                .exercise(&i.item.exercise_id)
                .unwrap();
            for m in &e.muscles {
                if m.participation == Participation::Primary {
                    *per_muscle.entry(&m.muscle_id).or_default() +=
                        i.item.sets * i.item.duration_s.unwrap().max;
                }
            }
        }
        for (muscle, seconds) in per_muscle {
            assert!(
                seconds <= crate::exercise::STRETCH_SESSION_MAX_S,
                "{muscle}"
            );
        }
    }

    #[test]
    fn minors_never_get_heavy_loads() {
        let all = guides(GYM, TrainingExperience::Advanced, 16, &[]);
        let strength = all.guides.iter().find(|g| g.id == "strength").unwrap();
        assert!(strength.warnings.iter().any(|w| w.contains("menor de 18")));
        let text = format!("{all:?}");
        for heavy in ["80 %", "100 %", "150 y 300", "pesad"] {
            assert!(!text.contains(heavy), "{heavy}");
        }
        assert!(text.contains("una hora al día"));
        for i in strength.routines.iter().flat_map(|r| &r.items) {
            assert_ne!(i.item.load_intent.as_deref(), Some("≥80 % 1RM"));
        }
        let adult = guides(GYM, TrainingExperience::Advanced, 18, &[]);
        let strength = adult.guides.iter().find(|g| g.id == "strength").unwrap();
        assert!(strength.warnings.iter().any(|w| w.contains("cargas altas")));
        assert!(strength.ideas.iter().any(|i| i.title.contains("80 %")));
        assert!(!format!("{adult:?}").contains("una hora al día"));
    }

    #[test]
    fn a_routine_already_added_is_known_by_its_name() {
        let all = guides(GYM, TrainingExperience::Beginner, 35, &["pádel: FUERZA "]);
        assert!(routine(&all, "padel-strength").added);
        assert!(!routine(&all, "padel-jumps").added);
    }

    #[test]
    fn jumps_only_come_with_the_routines_that_say_so() {
        let all = guides(GYM, TrainingExperience::Advanced, 35, &[]);
        for r in all.guides.iter().flat_map(|g| &g.routines) {
            let jumps = r.items.iter().any(|i| {
                ExerciseCatalog::bundled()
                    .exercise(&i.item.exercise_id)
                    .unwrap()
                    .prescription_kind
                    == PrescriptionKind::Plyometric
            });
            assert_eq!(
                jumps,
                ["padel-jumps", "padel-warm-up"].contains(&r.id.as_str()),
                "{}",
                r.id
            );
        }
    }

    #[test]
    fn broken_content_is_rejected() {
        for (from, to) in [
            (
                "\"options\": [\"lateral-lunge\"]",
                "\"options\": [\"nope\"]",
            ),
            ("\"options\": [\"lateral-lunge\"]", "\"options\": []"),
            (
                "\"sources\": [\"dahmen-2023\"]",
                "\"sources\": [\"nobody\"]",
            ),
            ("\"art\": \"farmers-carry\"", "\"art\": \"nope\""),
            ("\"id\": \"longevity\"", "\"id\": \"padel\""),
            (
                "\"options\": [\"cossack-squat\", \"lateral-lunge\"]",
                "\"options\": [\"push-up\"]",
            ),
            ("\"why\": \"Bíceps\"", "\"why\": \" \""),
        ] {
            let json = GUIDES_JSON.replacen(from, to, 1);
            assert_ne!(json, GUIDES_JSON, "{from}");
            assert!(
                GuideCatalog::from_json(&json, ExerciseCatalog::bundled()).is_err(),
                "{to}"
            );
        }
    }
}
