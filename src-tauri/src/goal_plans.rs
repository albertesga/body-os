//! Phase plans of goals: catalog copies, views with what is left, edits and a workout
//! started from a phase. Rules and validation live in `body_os_domain::goals::{plan,
//! phases}`; this module only joins them with the library, the profile and storage.

use body_os_domain::civil_date::CivilDate;
use body_os_domain::exercise::{ExerciseLookup, Library, PrescriptionBasis, ValueRange};
use body_os_domain::goals::goal::{GoalAttempt, GoalStage};
use body_os_domain::goals::phases::{
    not_applicable, numeric_phases, remaining, skill_estimate, skill_phases, GoalRemaining, Phase,
};
use body_os_domain::goals::plan::{
    check_plan, Dose, NewPlanItem, PhaseRef, PlanBasis, PlanItem, PlanItemInput, PlanRole,
    SupportDef, PRACTICE_BASIS_TEXT, USER_BASIS_TEXT,
};
use body_os_domain::goals::progress::MilestoneStatus;
use body_os_domain::goals::{GoalCatalog, GoalKind, GoalRecord, PerformanceTemplate, StageDef};
use body_os_domain::plan::{item_prescription, SlotRole};
use body_os_domain::profile::GoalId;
use body_os_domain::workout::PlannedPrescription;
use body_os_domain::ValidationError;
use body_os_storage::{NewWorkout, NewWorkoutExercise};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::goals::{GoalDetail, GoalSummary};

/// Context of the days-per-week value of a support exercise: the frequency itself is a
/// product criterion; ACSM 2026 asks for strength training ≥2 days/week.
const SUPPORT_DAYS_TEXT: &str = "Días por semana: pauta orientativa, sin referencia verificada. Contexto: entrenar la fuerza ≥2 días por semana con todos los grandes grupos (ACSM 2026, Currier et al., Med Sci Sports Exerc 2026;58(4):851–872).";

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PracticeView {
    pub item: PlanItem,
    /// The item's own name or the phase's.
    pub name: String,
    pub basis_text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SupportView {
    pub item: PlanItem,
    pub exercise_name: String,
    /// Still in the library and not archived: it can be trained.
    pub available: bool,
    pub basis_text: String,
    /// Bases of the app's prescription (verified or heuristic) for prescription items.
    pub bases: Vec<PrescriptionBasis>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct GoalPhaseView {
    pub phase: Phase,
    pub practice: Option<PracticeView>,
    pub support: Vec<SupportView>,
    /// The app has a plan for this phase ("Volver a la pauta de la app").
    pub has_catalog_plan: bool,
    /// At least one support exercise available: "Entrenar esta fase".
    pub can_train: bool,
}

fn invalid(field: &str, msg: &str) -> AppError {
    ValidationError::new(field, msg).into()
}

/// Phases of a goal from its summary (values already computed there).
pub(crate) fn phases_of(
    s: &GoalSummary,
    stages: &[GoalStage],
    attempts: &[GoalAttempt],
    milestones: &[MilestoneStatus],
) -> Vec<Phase> {
    match s.goal.kind {
        GoalKind::Skill => skill_phases(stages, attempts),
        GoalKind::Free | GoalKind::Performance => match (s.target_si, s.direction) {
            (Some(t), Some(dir)) => numeric_phases(s.start_si, t, s.current_si, dir, milestones),
            _ => vec![],
        },
    }
}

pub(crate) fn remaining_of(s: &GoalSummary, phases: &[Phase], today: CivilDate) -> GoalRemaining {
    match s.goal.kind {
        GoalKind::Skill => {
            let due = s.due_date.as_deref().and_then(CivilDate::parse);
            let e = skill_estimate(phases, &s.goal.created_at, today, due);
            remaining(phases, None, e)
        }
        _ => {
            let reached = s.state == body_os_domain::dashboard::TargetState::Reached;
            let left = match (s.current_si, s.target_si) {
                _ if reached => Some(0.0),
                (Some(c), Some(t)) => Some((t - c).abs()),
                _ => None,
            };
            remaining(phases, left, not_applicable())
        }
    }
}

fn catalog() -> &'static GoalCatalog {
    GoalCatalog::bundled()
}

/// Template of a performance goal: the one offering its destination.
fn template_of(g: &GoalRecord) -> Option<&'static PerformanceTemplate> {
    let t = g.target_ref.as_ref()?;
    catalog().performance_templates.iter().find(|tpl| {
        tpl.options
            .iter()
            .any(|o| o.target_kind == t.kind && o.ref_id == t.ref_id)
    })
}

/// Catalog stage with the same (Spanish) name in the goal's skill.
fn stage_def<'a>(g: &GoalRecord, name: &str) -> Option<&'a StageDef> {
    let skill = catalog().skill(g.skill_id.as_deref()?)?;
    skill.stages.iter().find(|d| d.name.es == name)
}

fn support_item(lib: &Library<'_>, goal: GoalId, def: &SupportDef) -> Option<NewPlanItem> {
    let ex = lib.exercise(&def.exercise_id).filter(|e| !e.is_hidden())?;
    let p = item_prescription(goal, ex, SlotRole::Accessory);
    let per_side = !matches!(
        ex.laterality,
        body_os_domain::exercise::Laterality::Bilateral
    );
    Some(NewPlanItem {
        role: PlanRole::Support,
        exercise_id: Some(def.exercise_id.clone()),
        name: None,
        dose: Dose {
            sets: ValueRange {
                min: p.sets,
                max: p.sets,
            },
            reps: p.reps,
            seconds: p.duration_s,
            per_side,
            rest_s: p.rest_s.clamp(15, 300),
            days_per_week: def.days_per_week,
        },
        rir_target: p.rir_target,
        cues: vec![],
        basis: PlanBasis::Prescription,
    })
}

fn stage_items(lib: &Library<'_>, goal: GoalId, def: &StageDef) -> Vec<NewPlanItem> {
    let mut out = vec![NewPlanItem {
        role: PlanRole::Practice,
        exercise_id: None,
        name: None,
        dose: def.plan.practice.dose,
        rir_target: None,
        cues: def.plan.practice.cues.clone(),
        basis: PlanBasis::Catalog,
    }];
    out.extend(
        def.plan
            .support
            .iter()
            .filter_map(|s| support_item(lib, goal, s)),
    );
    out
}

impl AppState {
    /// The app's plan for one phase of a goal, if it has one.
    fn catalog_phase_plan(
        &self,
        lib: &Library<'_>,
        goal: GoalId,
        g: &GoalRecord,
        stages: &[GoalStage],
        phase: PhaseRef,
    ) -> Option<Vec<NewPlanItem>> {
        match (g.kind, phase) {
            (GoalKind::Skill, PhaseRef::Stage { stage_id }) => {
                let st = stages.iter().find(|s| s.id == stage_id)?;
                stage_def(g, &st.name).map(|d| stage_items(lib, goal, d))
            }
            (GoalKind::Performance, PhaseRef::Milestone { .. } | PhaseRef::Final) => {
                let tpl = template_of(g)?;
                let items: Vec<NewPlanItem> = tpl
                    .support
                    .iter()
                    .filter_map(|s| support_item(lib, goal, s))
                    .collect();
                (!items.is_empty()).then_some(items)
            }
            _ => None,
        }
    }

    /// Copies the app's plan to a goal once: at creation, and for goals created before
    /// plans existed (stages whose name matches the catalog; renamed or own stages stay
    /// without plan). Idempotent.
    pub fn seed_goal_plan(&self, goal_id: u32, now: &str) -> Result<(), AppError> {
        let db = self.db()?;
        let Some(g) = db.goal(goal_id)? else {
            return Ok(());
        };
        let stages = db.goal_stages(goal_id)?;
        let phases: Vec<PhaseRef> = match g.kind {
            GoalKind::Skill => stages
                .iter()
                .map(|s| PhaseRef::Stage { stage_id: s.id })
                .collect(),
            GoalKind::Performance => db
                .goal_milestones(goal_id)?
                .iter()
                .map(|m| PhaseRef::Milestone { milestone_id: m.id })
                .chain(std::iter::once(PhaseRef::Final))
                .collect(),
            GoalKind::Free => vec![],
        };
        let goal = self.goal()?;
        let plans = self.with_library(|lib| {
            Ok(phases
                .into_iter()
                .filter_map(|p| {
                    self.catalog_phase_plan(lib, goal, &g, &stages, p)
                        .map(|items| (p, items))
                })
                .collect::<Vec<_>>())
        })?;
        db.seed_goal_plan(goal_id, &plans, now)?;
        Ok(())
    }

    /// Run at start-up: every goal without its plan receives it.
    /// A goal that fails is logged and left for the next start; the rest go on.
    pub fn seed_goal_plans(&self, now: &str) -> Result<(), AppError> {
        for id in self.db()?.unseeded_goals()? {
            if let Err(e) = self.seed_goal_plan(id, now) {
                eprintln!("goal plan seed failed for goal {id}: {e:?}");
            }
        }
        Ok(())
    }

    pub(crate) fn phase_views(
        &self,
        g: &GoalRecord,
        stages: &[GoalStage],
        phases: Vec<Phase>,
    ) -> Result<Vec<GoalPhaseView>, AppError> {
        let items = self.db()?.goal_plan_items(g.id)?;
        let goal = self.goal()?;
        self.with_library(|lib| {
            Ok(phases
                .into_iter()
                .map(|phase| {
                    let mut practice = None;
                    let mut support = vec![];
                    for (_, it) in items.iter().filter(|(k, _)| *k == phase.key) {
                        match it.role {
                            PlanRole::Practice => {
                                practice = Some(PracticeView {
                                    name: it.name.clone().unwrap_or_else(|| phase.name.clone()),
                                    basis_text: match it.basis {
                                        PlanBasis::User => USER_BASIS_TEXT.into(),
                                        _ => PRACTICE_BASIS_TEXT.into(),
                                    },
                                    item: it.clone(),
                                });
                            }
                            PlanRole::Support => {
                                let id = it.exercise_id.clone().unwrap_or_default();
                                let ex = lib.exercise(&id);
                                let bases = match (it.basis, ex) {
                                    (PlanBasis::Prescription, Some(e)) => {
                                        item_prescription(goal, e, SlotRole::Accessory).bases
                                    }
                                    _ => vec![],
                                };
                                support.push(SupportView {
                                    exercise_name: ex
                                        .map_or_else(|| id.clone(), |e| e.name.es.clone()),
                                    available: ex.is_some_and(|e| !e.is_hidden()),
                                    basis_text: match it.basis {
                                        PlanBasis::User => USER_BASIS_TEXT.into(),
                                        _ => SUPPORT_DAYS_TEXT.into(),
                                    },
                                    bases,
                                    item: it.clone(),
                                });
                            }
                        }
                    }
                    let can_train = support.iter().any(|s| s.available);
                    let has_catalog_plan = self
                        .catalog_phase_plan(lib, goal, g, stages, phase.key)
                        .is_some();
                    GoalPhaseView {
                        phase,
                        practice,
                        support,
                        has_catalog_plan,
                        can_train,
                    }
                })
                .collect())
        })
    }

    pub fn set_goal_phase_plan(
        &self,
        goal_id: u32,
        phase: PhaseRef,
        items: Vec<PlanItemInput>,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        CivilDate::parse_local_today(today, now)?;
        let g = self.open_goal_pub(goal_id)?;
        let items = check_plan(items)?;
        self.with_library(|lib| {
            for i in &items {
                if let Some(id) = &i.exercise_id {
                    if !lib.exercise(id).is_some_and(|e| !e.is_hidden()) {
                        return Err(invalid(
                            "exercise_id",
                            "El ejercicio no existe o está archivado.",
                        ));
                    }
                }
            }
            Ok(())
        })?;
        if g.kind == GoalKind::Skill && !matches!(phase, PhaseRef::Stage { .. })
            || g.kind != GoalKind::Skill && matches!(phase, PhaseRef::Stage { .. })
        {
            return Err(invalid("phase", "Fase no válida."));
        }
        // An item sent back unchanged keeps its basis (catalog or prescription); only
        // what the user changed becomes "Pauta tuya".
        let stored: Vec<PlanItem> = self
            .db()?
            .goal_plan_items(goal_id)?
            .into_iter()
            .filter(|(k, _)| *k == phase)
            .map(|(_, it)| it)
            .collect();
        let new: Vec<NewPlanItem> = items
            .into_iter()
            .map(|i| {
                let kept = stored
                    .iter()
                    .find(|s| {
                        s.role == i.role
                            && s.exercise_id == i.exercise_id
                            && s.name == i.name
                            && s.dose == i.dose
                            && s.rir_target == i.rir_target
                            && s.cues == i.cues
                    })
                    .map(|s| s.basis);
                let mut n = NewPlanItem::from(i);
                if let Some(b) = kept {
                    n.basis = b;
                }
                n
            })
            .collect();
        if !self.db()?.replace_phase_plan(goal_id, phase, &new, now)? {
            return Err(invalid("phase", "Fase no válida."));
        }
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn reset_goal_phase_plan(
        &self,
        goal_id: u32,
        phase: PhaseRef,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        CivilDate::parse_local_today(today, now)?;
        let g = self.open_goal_pub(goal_id)?;
        let stages = self.db()?.goal_stages(goal_id)?;
        let goal = self.goal()?;
        let items = self
            .with_library(|lib| Ok(self.catalog_phase_plan(lib, goal, &g, &stages, phase)))?
            .ok_or_else(|| invalid("phase", "Esta fase no tiene pauta de la app."))?;
        if !self.db()?.replace_phase_plan(goal_id, phase, &items, now)? {
            return Err(invalid("phase", "Fase no válida."));
        }
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    /// Free session of today with the phase's available support exercises, in order,
    /// and their dose as the prescription.
    pub(crate) fn phase_workout(
        &self,
        goal_id: u32,
        phase: PhaseRef,
        now: &str,
    ) -> Result<NewWorkout, AppError> {
        let db = self.db()?;
        let g = db
            .goal(goal_id)?
            .ok_or_else(|| invalid("goal_id", "Objetivo no encontrado."))?;
        if !g.status.is_open() {
            return Err(invalid(
                "status",
                "Este objetivo está completado o abandonado. Reábrelo para entrenarlo.",
            ));
        }
        if !db.phase_is_live(goal_id, phase)? {
            return Err(invalid("phase", "Fase no válida."));
        }
        let items: Vec<PlanItem> = db
            .goal_plan_items(goal_id)?
            .into_iter()
            .filter(|(k, it)| *k == phase && it.role == PlanRole::Support)
            .map(|(_, it)| it)
            .collect();
        let mut exercises = vec![];
        for it in items {
            let id = it.exercise_id.clone().unwrap_or_default();
            let found = self.with_library(|lib| {
                Ok(lib
                    .exercise(&id)
                    .filter(|e| !e.is_hidden())
                    .map(|e| e.name.es.clone()))
            })?;
            let Some(name) = found else { continue };
            let planned = PlannedPrescription {
                sets: it.dose.sets.max,
                reps: it.dose.reps,
                duration_s: it.dose.seconds,
                rir_target: it.rir_target,
                rest_s: it.dose.rest_s,
                load_intent: None,
            };
            let sets = self.prefilled(&id, &planned)?;
            exercises.push(NewWorkoutExercise {
                exercise_id: id,
                exercise_name: name,
                origin: body_os_domain::workout::WorkoutItemOrigin::Planned,
                replaced_exercise_id: None,
                planned,
                sets,
            });
        }
        if exercises.is_empty() {
            return Err(invalid(
                "phase",
                "Esta fase no tiene ejercicios de apoyo de la biblioteca.",
            ));
        }
        Ok(NewWorkout {
            calendar_entry_id: None,
            routine_id: None,
            routine_version_id: None,
            title: g.title.clone(),
            planned_duration_s: None,
            started_at: now.to_string(),
            exercises,
        })
    }
}

#[tauri::command]
pub fn set_goal_phase_plan(
    state: State<'_, AppState>,
    goal_id: u32,
    phase: PhaseRef,
    items: Vec<PlanItemInput>,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.set_goal_phase_plan(goal_id, phase, items, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn reset_goal_phase_plan(
    state: State<'_, AppState>,
    goal_id: u32,
    phase: PhaseRef,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.reset_goal_phase_plan(goal_id, phase, &today, utc_offset_min, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::state_with_profile;
    use crate::workout::StartWorkout;
    use body_os_domain::assessment::{Direction, DisplayUnit, Side};
    use body_os_domain::dashboard::TargetKind;
    use body_os_domain::goals::goal::{FreeTarget, GoalAttemptInput, StageInput, TargetRef};
    use body_os_domain::goals::phases::{EstimateStatus, PhaseState};
    use body_os_domain::goals::{GoalCategory, GoalInput, GoalPriority, GoalStatus};
    use body_os_storage::NewGoal;

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn state() -> AppState {
        state_with_profile(GoalId::HealthLongevity, 5400)
    }

    fn input(kind: GoalKind, title: &str) -> GoalInput {
        GoalInput {
            kind,
            title: title.into(),
            category: GoalCategory::Other,
            priority: GoalPriority::Medium,
            due_date: None,
            skill_id: None,
            stages: vec![],
            initial_reached: 0,
            target_ref: None,
            target_value_si: None,
            free: None,
            milestones: vec![],
        }
    }

    fn l_sit(s: &AppState, reached: u32) -> GoalDetail {
        let mut i = input(GoalKind::Skill, "L-sit");
        i.skill_id = Some("l-sit".into());
        i.initial_reached = reached;
        s.create_goal(i, TODAY, 60, NOW).unwrap()
    }

    fn stage_ref(d: &GoalDetail, i: usize) -> PhaseRef {
        d.phases[i].phase.key
    }

    #[test]
    fn skill_goal_copies_the_plan_of_every_phase() {
        let s = state();
        let d = l_sit(&s, 1);
        assert_eq!(d.phases.len(), 6);
        assert_eq!(d.phases[0].phase.state, PhaseState::Reached);
        assert_eq!(d.phases[1].phase.state, PhaseState::Current);
        assert_eq!(d.phases[1].phase.name, "Tuck L-sit");
        let p = d.phases[1].practice.as_ref().unwrap();
        assert_eq!(p.name, "Tuck L-sit");
        assert_eq!(p.basis_text, PRACTICE_BASIS_TEXT);
        assert!(p.item.dose.seconds.is_some() && p.item.cues.len() >= 2);
        let sup = &d.phases[1].support;
        assert_eq!(
            sup[0].item.exercise_id.as_deref(),
            Some("hanging-knee-raise")
        );
        assert_eq!(sup[0].exercise_name, "Elevación de rodillas colgado");
        // Support dose = the app's prescription for that exercise, with its bases.
        let lib_ex = body_os_domain::exercise::ExerciseCatalog::bundled()
            .exercise("hanging-knee-raise")
            .unwrap();
        let rx = item_prescription(GoalId::HealthLongevity, lib_ex, SlotRole::Accessory);
        assert_eq!(sup[0].item.dose.sets.max, rx.sets);
        assert_eq!(sup[0].item.dose.reps, rx.reps);
        assert_eq!(sup[0].bases, rx.bases);
        assert!(d.phases.iter().all(|p| p.has_catalog_plan));
        assert!(d.phases[1].can_train);
        // Total.
        let r = &d.summary.remaining;
        assert_eq!(
            (r.current_phase, r.total_phases, r.phases_left),
            (Some(2), 6, 5)
        );
        assert_eq!(r.estimate.status, EstimateStatus::NotEnoughData);
    }

    #[test]
    fn what_is_left_in_the_current_phase() {
        let s = state();
        let d = l_sit(&s, 4);
        let stage_id = match stage_ref(&d, 4) {
            PhaseRef::Stage { stage_id } => stage_id,
            _ => unreachable!(),
        };
        for v in [4.0, 6.0] {
            s.record_goal_attempt(
                GoalAttemptInput {
                    goal_id: d.summary.goal.id,
                    stage_id: Some(stage_id),
                    performed_at: "2026-12-10T11:00:00Z".into(),
                    performed_on: TODAY.into(),
                    success: false,
                    value_si: None,
                    duration_s: Some(v),
                    notes: None,
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap();
        }
        let d = s.get_goal(d.summary.goal.id, TODAY, 60, NOW).unwrap();
        let ph = &d.phases[4].phase;
        assert_eq!(ph.name, "L-sit de 10 segundos");
        assert_eq!((ph.best, ph.left, ph.pct), (Some(6.0), Some(4.0), Some(60)));
        assert_eq!(d.summary.remaining.current_phase, Some(5));
    }

    #[test]
    fn editing_and_resetting_a_phase_plan() {
        let s = state();
        let d = l_sit(&s, 0);
        let id = d.summary.goal.id;
        let phase = stage_ref(&d, 1);
        let mut practice = PlanItemInput {
            role: PlanRole::Practice,
            exercise_id: None,
            name: None,
            dose: d.phases[1].practice.as_ref().unwrap().item.dose,
            rir_target: None,
            cues: vec!["Rodillas al pecho".into()],
        };
        practice.dose.sets = ValueRange { min: 4, max: 4 };
        practice.dose.seconds = Some(ValueRange { min: 15, max: 15 });
        // Changing only the practice keeps the support exercises' basis.
        let support_inputs: Vec<PlanItemInput> = d.phases[1]
            .support
            .iter()
            .map(|x| PlanItemInput {
                role: PlanRole::Support,
                exercise_id: x.item.exercise_id.clone(),
                name: None,
                dose: x.item.dose,
                rir_target: x.item.rir_target,
                cues: x.item.cues.clone(),
            })
            .collect();
        let mut both = vec![practice.clone()];
        both.extend(support_inputs);
        let kept = s
            .set_goal_phase_plan(id, phase, both, TODAY, 60, NOW)
            .unwrap();
        assert_eq!(
            kept.phases[1].practice.as_ref().unwrap().basis_text,
            USER_BASIS_TEXT
        );
        assert!(kept.phases[1]
            .support
            .iter()
            .all(|x| x.item.basis == PlanBasis::Prescription && !x.bases.is_empty()));
        let d2 = s
            .set_goal_phase_plan(id, phase, vec![practice.clone()], TODAY, 60, NOW)
            .unwrap();
        let p = d2.phases[1].practice.as_ref().unwrap();
        assert_eq!(p.basis_text, USER_BASIS_TEXT);
        assert_eq!(p.item.dose.seconds, Some(ValueRange { min: 15, max: 15 }));
        assert!(d2.phases[1].support.is_empty());
        assert!(!d2.phases[1].can_train);
        // The catalog is unchanged.
        let def = &GoalCatalog::bundled().skill("l-sit").unwrap().stages[1];
        assert_ne!(
            def.plan.practice.dose.seconds,
            Some(ValueRange { min: 15, max: 15 })
        );
        // Back to the app's plan.
        let d3 = s.reset_goal_phase_plan(id, phase, TODAY, 60, NOW).unwrap();
        assert_eq!(
            d3.phases[1].practice.as_ref().unwrap().basis_text,
            PRACTICE_BASIS_TEXT
        );
        assert_eq!(d3.phases[1].support.len(), def.plan.support.len());
        // Out of range, unknown exercise, wrong phase kind.
        let mut zero = practice.clone();
        zero.dose.sets = ValueRange { min: 0, max: 0 };
        let e = s
            .set_goal_phase_plan(id, phase, vec![zero], TODAY, 60, NOW)
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("sets"));
        let unknown = PlanItemInput {
            role: PlanRole::Support,
            exercise_id: Some("tuck-l-sit-machine".into()),
            name: None,
            dose: practice.dose,
            rir_target: None,
            cues: vec![],
        };
        assert!(s
            .set_goal_phase_plan(id, phase, vec![unknown], TODAY, 60, NOW)
            .is_err());
        assert!(s
            .set_goal_phase_plan(id, PhaseRef::Final, vec![], TODAY, 60, NOW)
            .is_err());
        // Closed goals are read-only.
        s.set_goal_status(id, GoalStatus::Abandoned, TODAY, 60, NOW)
            .unwrap();
        assert!(s
            .set_goal_phase_plan(id, phase, vec![practice], TODAY, 60, NOW)
            .is_err());
        assert!(s.reset_goal_phase_plan(id, phase, TODAY, 60, NOW).is_err());
    }

    #[test]
    fn goals_created_before_plans_are_seeded_once() {
        let s = state();
        let names = [
            "Pike hold",
            "Mi subida por la pared",
            "Pino con el pecho a la pared",
        ];
        let stages: Vec<StageInput> = names
            .iter()
            .map(|n| StageInput {
                id: None,
                name: n.to_string(),
                criterion: None,
            })
            .collect();
        let id = s
            .db()
            .unwrap()
            .create_goal(
                &NewGoal {
                    kind: GoalKind::Skill,
                    title: "Handstand".into(),
                    category: GoalCategory::Calisthenics,
                    skill_id: Some("handstand".into()),
                    target_ref: None,
                    free: None,
                    start_stages: Some(0),
                    due_date: None,
                    priority: GoalPriority::Medium,
                },
                &stages,
                0,
                &[],
                "2026-12-09T10:00:00Z",
            )
            .unwrap();
        s.seed_goal_plans(NOW).unwrap();
        s.seed_goal_plans(NOW).unwrap();
        let d = s.get_goal(id, TODAY, 60, NOW).unwrap();
        assert!(d.phases[0].practice.is_some());
        assert!(d.phases[1].practice.is_none() && !d.phases[1].has_catalog_plan);
        assert!(d.phases[2].practice.is_some());
        let n = s.db().unwrap().goal_plan_items(id).unwrap().len();
        let expected: usize = [0, 2]
            .iter()
            .map(|&i| {
                1 + GoalCatalog::bundled().skill("handstand").unwrap().stages[i]
                    .plan
                    .support
                    .len()
            })
            .sum();
        assert_eq!(n, expected);
    }

    #[test]
    fn training_a_phase_starts_a_free_session_with_its_support() {
        let s = state();
        let d = l_sit(&s, 0);
        let id = d.summary.goal.id;
        let phase = stage_ref(&d, 1);
        let w = s
            .start_workout(StartWorkout::GoalPhase { goal_id: id, phase }, TODAY, NOW)
            .unwrap();
        let ids: Vec<&str> = w
            .session
            .exercises
            .iter()
            .map(|e| e.exercise_id.as_str())
            .collect();
        let expected: Vec<&str> = d.phases[1]
            .support
            .iter()
            .map(|s| s.item.exercise_id.as_deref().unwrap())
            .collect();
        assert_eq!(ids, expected);
        assert_eq!(
            w.session.exercises[0].planned.reps,
            d.phases[1].support[0].item.dose.reps
        );
        assert_eq!(w.session.routine_id, None);
        // One session at a time.
        assert!(s
            .start_workout(StartWorkout::GoalPhase { goal_id: id, phase }, TODAY, NOW)
            .is_err());
        s.cancel_workout(NOW).unwrap();
        // A phase without support exercises cannot be trained.
        s.set_goal_phase_plan(id, phase, vec![], TODAY, 60, NOW)
            .unwrap();
        let e = s
            .start_workout(StartWorkout::GoalPhase { goal_id: id, phase }, TODAY, NOW)
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("phase"));
    }

    #[test]
    fn free_and_performance_goals_have_stretch_phases() {
        let s = state();
        let mut i = input(GoalKind::Free, "10 dominadas");
        i.free = Some(FreeTarget {
            unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            start_si: 0.0,
            target_si: 10.0,
        });
        i.milestones = vec![3.0, 6.0];
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert_eq!(d.phases.len(), 3);
        assert_eq!(d.phases[2].phase.key, PhaseRef::Final);
        assert!(d
            .phases
            .iter()
            .all(|p| p.practice.is_none() && !p.has_catalog_plan));
        assert_eq!(d.summary.remaining.left_si, Some(10.0));
        // A removed milestone is no longer a phase that can be trained or edited.
        let removed = match d.phases[0].phase.key {
            PhaseRef::Milestone { milestone_id } => milestone_id,
            _ => unreachable!(),
        };
        s.set_goal_milestones(d.summary.goal.id, vec![5.0], TODAY, 60, NOW)
            .unwrap();
        let gone = PhaseRef::Milestone {
            milestone_id: removed,
        };
        assert!(s
            .start_workout(
                StartWorkout::GoalPhase {
                    goal_id: d.summary.goal.id,
                    phase: gone
                },
                TODAY,
                NOW
            )
            .is_err());
        assert!(s
            .set_goal_phase_plan(d.summary.goal.id, gone, vec![], TODAY, 60, NOW)
            .is_err());

        let mut run = input(GoalKind::Free, "5 km");
        run.free = Some(FreeTarget {
            unit: DisplayUnit::S,
            direction: Direction::LowerBetter,
            start_si: 1800.0,
            target_si: 1500.0,
        });
        let r = s.create_goal(run, TODAY, 60, NOW).unwrap();
        let r = s
            .record_goal_attempt(
                GoalAttemptInput {
                    goal_id: r.summary.goal.id,
                    stage_id: None,
                    performed_at: "2026-12-10T11:00:00Z".into(),
                    performed_on: TODAY.into(),
                    success: true,
                    value_si: Some(1650.0),
                    duration_s: None,
                    notes: None,
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap()
            .detail;
        assert_eq!(r.summary.remaining.left_si, Some(150.0));
        assert_eq!(r.phases[0].phase.pct, Some(50));
        assert_eq!(
            d.summary.remaining.estimate.status,
            EstimateStatus::NotApplicable
        );

        let mut b = input(GoalKind::Performance, "Press banca");
        b.target_ref = Some(TargetRef {
            kind: TargetKind::ExerciseE1rm,
            ref_id: "barbell-bench-press".into(),
            side: Side::None,
        });
        b.target_value_si = Some(100.0);
        let d = s.create_goal(b, TODAY, 60, NOW).unwrap();
        assert_eq!(d.phases.len(), 1);
        let sup: Vec<&str> = d.phases[0]
            .support
            .iter()
            .map(|s| s.item.exercise_id.as_deref().unwrap())
            .collect();
        assert_eq!(
            sup,
            ["barbell-bench-press", "close-grip-bench-press", "push-up"]
        );
        assert!(d.phases[0].has_catalog_plan);
    }
}
