//! Bundled skills (with their stages) and performance templates. Progressions are the
//! app's own orientation unless `source` names a verified source of the assessment
//! catalog; the UI labels `source: null` as "sin fuente verificada".

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::goal::Criterion;
use super::plan::{check_support_defs, StagePlanDef, SupportDef};
use super::{SkillCategory, SkillLevel, MAX_NAME_CHARS, MAX_STAGES, MIN_STAGES};
use crate::anatomy::LocalizedName;
use crate::assessment::{is_kebab_case, AssessmentCatalog, SourceStatus};
use crate::dashboard::TargetKind;
use crate::exercise::{ExerciseCatalog, ExerciseLookup};

const SKILLS_JSON: &str = include_str!("../../../../data/goals/skills.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StageDef {
    pub name: LocalizedName,
    pub criterion: Option<Criterion>,
    /// What to train in this stage (phase): practice and support exercises.
    pub plan: StagePlanDef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillDef {
    pub id: String,
    pub category: SkillCategory,
    pub name: LocalizedName,
    pub level: SkillLevel,
    /// Advanced, or high load on wrists, shoulders or spine: the stop guideline is
    /// shown before recording an attempt.
    pub demanding: bool,
    pub description: String,
    /// Exercise of the library whose illustration represents the challenge: the movement
    /// itself when the library has it, otherwise the closest one (the UI names it).
    pub art: String,
    /// Id of a verified source of the assessment catalog, or None (no verified source).
    pub source: Option<String>,
    pub stages: Vec<StageDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PerformanceOption {
    pub target_kind: TargetKind,
    pub ref_id: String,
    pub label: String,
    /// The metric is measured on each side, so the target needs one.
    #[serde(default)]
    pub per_side: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PerformanceTemplate {
    pub id: String,
    pub name: LocalizedName,
    pub options: Vec<PerformanceOption>,
    /// Support exercises of the library for this kind of target (may be empty).
    #[serde(default)]
    pub support: Vec<SupportDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalCatalog {
    pub version: u32,
    pub skills: Vec<SkillDef>,
    pub performance_templates: Vec<PerformanceTemplate>,
}

fn name_ok(n: &LocalizedName) -> bool {
    let ok = |s: &str| !s.trim().is_empty() && s.chars().count() <= MAX_NAME_CHARS;
    ok(&n.es) && ok(&n.en)
}

fn check_support_ids(support: &[SupportDef], exercises: &dyn ExerciseLookup) -> Result<(), String> {
    for s in support {
        if exercises.exercise(&s.exercise_id).is_none() {
            return Err(format!("apoyo desconocido {}", s.exercise_id));
        }
    }
    Ok(())
}

impl GoalCatalog {
    pub fn from_json(
        json: &str,
        assessments: &AssessmentCatalog,
        exercises: &dyn ExerciseLookup,
    ) -> Result<Self, String> {
        let c: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        c.check_integrity(assessments, exercises)?;
        Ok(c)
    }

    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<GoalCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(
                SKILLS_JSON,
                AssessmentCatalog::bundled(),
                ExerciseCatalog::bundled(),
            )
            .expect("bundled goal catalog is valid")
        })
    }

    pub fn skill(&self, id: &str) -> Option<&SkillDef> {
        self.skills.iter().find(|s| s.id == id)
    }

    pub fn check_integrity(
        &self,
        assessments: &AssessmentCatalog,
        exercises: &dyn ExerciseLookup,
    ) -> Result<(), String> {
        let ids: HashSet<&str> = self.skills.iter().map(|s| s.id.as_str()).collect();
        if ids.len() != self.skills.len() {
            return Err("ids de habilidad duplicados".into());
        }
        for s in &self.skills {
            let id = &s.id;
            if !is_kebab_case(id) || !name_ok(&s.name) || s.description.trim().is_empty() {
                return Err(format!("{id}: id o textos no válidos"));
            }
            if !(MIN_STAGES..=MAX_STAGES).contains(&s.stages.len()) {
                return Err(format!("{id}: número de etapas fuera de rango"));
            }
            for st in &s.stages {
                if !name_ok(&st.name) {
                    return Err(format!("{id}: etapa sin nombre válido"));
                }
                if let Some(c) = &st.criterion {
                    c.validate("stages")
                        .map_err(|e| format!("{id}: {}", e.message))?;
                }
                st.plan
                    .check()
                    .map_err(|e| format!("{id} / {}: {e}", st.name.es))?;
                check_support_ids(&st.plan.support, exercises)
                    .map_err(|e| format!("{id} / {}: {e}", st.name.es))?;
            }
            if exercises
                .exercise(&s.art)
                .is_none_or(|e| e.media.is_empty())
            {
                return Err(format!("{id}: sin ilustración ({})", s.art));
            }
            if s.level == SkillLevel::Advanced && !s.demanding {
                return Err(format!("{id}: una habilidad avanzada debe ser exigente"));
            }
            if let Some(src) = &s.source {
                let verified = assessments
                    .source(src)
                    .is_some_and(|x| x.status == SourceStatus::Verified);
                if !verified {
                    return Err(format!("{id}: fuente no verificada {src}"));
                }
            }
        }
        let tids: HashSet<&str> = self
            .performance_templates
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        if tids.len() != self.performance_templates.len() {
            return Err("ids de plantilla duplicados".into());
        }
        for t in &self.performance_templates {
            if !is_kebab_case(&t.id) || !name_ok(&t.name) || t.options.is_empty() {
                return Err(format!("{}: plantilla no válida", t.id));
            }
            for o in &t.options {
                let known = match o.target_kind {
                    TargetKind::Assessment => {
                        assessments.metric(&o.ref_id).is_some_and(|m| !m.deprecated)
                    }
                    TargetKind::ExerciseE1rm => exercises.exercise(&o.ref_id).is_some(),
                };
                if !known || o.label.trim().is_empty() {
                    return Err(format!("{}: opción desconocida {}", t.id, o.ref_id));
                }
                let per_side = o.target_kind == TargetKind::Assessment
                    && assessments.metric(&o.ref_id).is_some_and(|m| m.per_side);
                if o.per_side != per_side {
                    return Err(format!("{}: lado mal indicado en {}", t.id, o.ref_id));
                }
            }
            check_support_defs(&t.support).map_err(|e| format!("{}: {e}", t.id))?;
            check_support_ids(&t.support, exercises).map_err(|e| format!("{}: {e}", t.id))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::goals::CriterionKind;

    fn cat() -> &'static GoalCatalog {
        GoalCatalog::bundled()
    }

    #[test]
    fn bundled_catalog_has_the_prompt_skills() {
        let count = |c| cat().skills.iter().filter(|s| s.category == c).count();
        assert_eq!(count(SkillCategory::Calisthenics), 26);
        assert_eq!(count(SkillCategory::Mobility), 8);
        assert_eq!(count(SkillCategory::Movement), 12);
        for id in [
            "pull-up",
            "ten-pull-ups",
            "muscle-up",
            "l-sit",
            "v-sit",
            "handstand",
            "freestanding-handstand",
            "handstand-push-up",
            "pistol-squat",
            "front-lever",
            "back-lever",
            "human-flag",
            "full-bridge",
            "bridge-walk-up",
            "front-split",
            "side-split",
            "pancake",
            "deep-squat",
            "overhead-mobility",
            "cartwheel",
            "bear-crawl",
            "crab-walk",
            "ape",
            "cossack-squat",
            "sit-through",
            "turkish-get-up",
            "first-push-up",
            "one-arm-push-up",
            "planche",
            "dragon-flag",
            "hollow-hold-60",
            "toe-touch",
            "nordic-curl",
            "fifty-burpees",
            "twenty-push-ups",
            "ten-dips",
            "toes-to-bar",
            "shrimp-squat",
            "crow-pose",
            "elbow-lever",
            "l-sit-pull-up",
            "double-unders",
            "hundred-squats",
            "forward-roll",
            "wall-walk",
            "headstand",
        ] {
            assert!(cat().skill(id).is_some(), "{id}");
        }
    }

    #[test]
    fn l_sit_and_handstand_follow_the_prompt() {
        let names = |id: &str| -> Vec<String> {
            cat()
                .skill(id)
                .unwrap()
                .stages
                .iter()
                .map(|s| s.name.en.clone())
                .collect()
        };
        assert_eq!(
            names("l-sit"),
            [
                "Support hold",
                "Tuck L-sit",
                "One-leg L-sit",
                "Full L-sit",
                "10-second L-sit",
                "20-second L-sit"
            ]
        );
        assert_eq!(
            names("handstand"),
            [
                "Pike hold",
                "Wall walk",
                "Chest-to-wall handstand",
                "Wall shoulder taps",
                "Freestanding handstand",
                "10-second handstand"
            ]
        );
        let fifth = &cat().skill("l-sit").unwrap().stages[4];
        assert_eq!(fifth.name.es, "L-sit de 10 segundos");
        assert_eq!(
            fifth.criterion,
            Some(Criterion {
                kind: CriterionKind::Seconds,
                value: 10.0
            })
        );
    }

    #[test]
    fn advanced_skills_are_demanding() {
        assert!(cat()
            .skills
            .iter()
            .filter(|s| s.level == SkillLevel::Advanced)
            .all(|s| s.demanding));
        let mut bad = cat().clone();
        assert!(bad
            .check_integrity(AssessmentCatalog::bundled(), ExerciseCatalog::bundled())
            .is_ok());
        let s = bad
            .skills
            .iter_mut()
            .find(|s| s.id == "side-split")
            .unwrap();
        s.demanding = false;
        assert!(bad
            .check_integrity(AssessmentCatalog::bundled(), ExerciseCatalog::bundled())
            .is_err());
    }

    #[test]
    fn no_progression_claims_an_unverified_source() {
        // Today none is verified: every skill must say so (source: null).
        assert!(cat().skills.iter().all(|s| s.source.is_none()));
    }

    #[test]
    fn a_template_says_when_its_metric_is_measured_by_side() {
        let mut bad = cat().clone();
        let option = &mut bad
            .performance_templates
            .iter_mut()
            .find(|t| t.id == "side-plank")
            .unwrap()
            .options[0];
        assert!(option.per_side);
        option.per_side = false;
        assert!(bad
            .check_integrity(AssessmentCatalog::bundled(), ExerciseCatalog::bundled())
            .is_err());
    }

    #[test]
    fn performance_templates_point_to_existing_metrics() {
        let ids: Vec<&str> = cat()
            .performance_templates
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "bench-press",
                "pull-ups",
                "dead-hang",
                "sprint-10m",
                "vertical-jump",
                "vo2max",
                "grip-strength",
                "squat",
                "deadlift",
                "sumo-deadlift",
                "overhead-press",
                "hip-thrust",
                "dips",
                "front-plank",
                "waist",
                "side-plank",
                "trunk-endurance",
                "broad-jump",
                "sprint-20m",
                "t-test",
                "cooper",
                "ankle-mobility",
                "thoracic-rotation",
                "front-squat",
                "barbell-row"
            ]
        );
    }

    #[test]
    fn the_first_push_up_goes_from_the_wall_to_the_floor() {
        let s = cat().skill("first-push-up").unwrap();
        assert_eq!((s.level, s.demanding), (SkillLevel::Beginner, false));
        assert_eq!(s.stages.first().unwrap().name.es, "Flexiones en la pared");
        assert_eq!(s.stages.last().unwrap().name.es, "Primera flexión completa");
        assert!(cat().skill("planche").unwrap().demanding);
    }

    #[test]
    fn a_challenge_needs_an_illustrated_exercise() {
        let mut exercises = ExerciseCatalog::bundled().clone();
        let plain = exercises.exercises.iter_mut().find(|e| e.id == "heel-walk");
        plain.unwrap().media.clear();
        for art in ["no-such-exercise", "heel-walk"] {
            let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
            v["skills"][0]["art"] = art.into();
            let r =
                GoalCatalog::from_json(&v.to_string(), AssessmentCatalog::bundled(), &exercises);
            assert!(r.err().is_some_and(|e| e.contains(art)));
        }
    }

    fn reload(json: &str) -> Result<GoalCatalog, String> {
        GoalCatalog::from_json(
            json,
            AssessmentCatalog::bundled(),
            ExerciseCatalog::bundled(),
        )
    }

    #[test]
    fn invalid_catalogs_fail() {
        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        let first = v["skills"][0].clone();
        let mut dup = first.clone();
        dup["id"] = "pull-up".into();
        v["skills"].as_array_mut().unwrap().push(dup);
        assert!(reload(&v.to_string()).unwrap_err().contains("duplicados"));

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["category"] = "dance".into();
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["stages"] = serde_json::json!([]);
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["stages"][0]["criterion"] =
            serde_json::json!({"kind": "seconds", "value": 5000});
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["source"] = "made-up-source".into();
        assert!(reload(&v.to_string()).unwrap_err().contains("fuente"));

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["performance_templates"][0]["options"][0]["ref_id"] = "nope".into();
        assert!(reload(&v.to_string()).is_err());
    }

    #[test]
    fn every_stage_has_a_plan_with_library_support() {
        let mut stages = 0;
        for s in &cat().skills {
            for st in &s.stages {
                stages += 1;
                assert!((2..=4).contains(&st.plan.practice.cues.len()), "{}", s.id);
                assert!(st.plan.support.len() <= 3);
                for sup in &st.plan.support {
                    assert!(ExerciseCatalog::bundled()
                        .exercise(&sup.exercise_id)
                        .is_some());
                }
            }
        }
        assert_eq!(stages, 236);
        // Unilateral stages say "por lado" and their dose is per side.
        let pistol = cat().skill("pistol-squat").unwrap();
        assert!(pistol.stages[..4]
            .iter()
            .all(|s| s.plan.practice.dose.per_side));
        let bench = &cat().performance_templates[0];
        assert_eq!(bench.support[0].exercise_id, "barbell-bench-press");
    }

    #[test]
    fn invalid_plans_fail() {
        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][3]["stages"][1]["plan"]["support"][0]["exercise_id"] =
            "tuck-l-sit-machine".into();
        assert!(reload(&v.to_string())
            .unwrap_err()
            .contains("tuck-l-sit-machine"));

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["stages"][0]
            .as_object_mut()
            .unwrap()
            .remove("plan");
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["stages"][0]["plan"]["practice"]["dose"]["sets"] =
            serde_json::json!({"min": 0, "max": 3});
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        v["skills"][0]["stages"][0]["plan"]["practice"]["cues"] = serde_json::json!(["Una"]);
        assert!(reload(&v.to_string()).is_err());

        let mut v: serde_json::Value = serde_json::from_str(SKILLS_JSON).unwrap();
        let sup =
            serde_json::json!({"exercise_id": "push-up", "days_per_week": {"min": 2, "max": 3}});
        let list = v["skills"][0]["stages"][0]["plan"]["support"]
            .as_array_mut()
            .unwrap();
        list.push(sup.clone());
        list.push(
            serde_json::json!({"exercise_id": "chin-up", "days_per_week": {"min": 2, "max": 3}}),
        );
        assert!(reload(&v.to_string()).unwrap_err().contains("3"));
    }
}
