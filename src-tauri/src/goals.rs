//! Goals, skill progressions, attempts and their media. Rules live in
//! `body_os_domain::goals`; performance goals read and write the per-metric targets of
//! the dashboard (one source of truth) and take current values from the same series.
//!
//! Media: the native file dialog is opened here, in Rust (the WebView has no dialog or
//! file-system permission and never sees a path). Files are identified by content,
//! copied to `<app data>/goal-media/` under a generated name and served read-only by id
//! through the `bodyos-media` protocol (see [`AppState::serve_media`]).

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use body_os_domain::assessment::{Direction, DisplayUnit, MetricCategory, Range, Side};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::dashboard::card::SeriesPoint;
use body_os_domain::dashboard::{
    CardSource, MetricCard, MetricTarget, PeriodKind, TargetInput, TargetKind, TargetState,
};
use body_os_domain::exercise::ExerciseLookup;
use body_os_domain::goals::goal::{
    check_due_date, check_milestones, check_stages, check_title, free_unit_range,
};
use body_os_domain::goals::media::{
    check_size, is_stored_name, parse_media_path, sniff, stored_name, unsupported, MediaType,
    DIALOG_EXTENSIONS, MAX_MEDIA_PER_ATTEMPT, SNIFF_BYTES,
};
use body_os_domain::goals::progress::{
    check_attempt_value, evaluate_attempt, milestone_statuses, numeric_progress, skill_progress,
    AttemptOutcome, MilestoneStatus, SkillProgress,
};
use body_os_domain::goals::{
    GoalAttempt, GoalAttemptInput, GoalCatalog, GoalCategory, GoalDetailsInput, GoalEvent,
    GoalEventKind, GoalInput, GoalKind, GoalMedia, GoalRecord, GoalStage, GoalStatus, SkillDef,
    StageInput, TargetRef, STOP_TEXT,
};
use body_os_domain::ValidationError;
use body_os_storage::{DetailsUpdate, NewEvent, NewGoal};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use body_os_domain::goals::phases::{not_applicable, GoalRemaining};

use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::goal_plans::{phases_of, remaining_of, GoalPhaseView};
use crate::media::{ranged, serve_clip, serve_recipe_video, MediaResponse, MEDIA_SCHEME};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct GoalSummary {
    pub goal: GoalRecord,
    /// Unit of start/current/target (None for skills, whose unit is "stage").
    pub display_unit: Option<DisplayUnit>,
    pub display_step_si: Option<f64>,
    pub direction: Option<Direction>,
    /// Name of the metric or exercise of a performance goal.
    pub target_name: Option<String>,
    pub has_active_target: bool,
    pub start_si: Option<f64>,
    pub current_si: Option<f64>,
    pub target_si: Option<f64>,
    /// Effective due date (a performance goal's comes from its metric target).
    pub due_date: Option<String>,
    pub progress_pct: Option<u32>,
    pub state: TargetState,
    pub skill: Option<SkillProgress>,
    pub next_milestone_si: Option<f64>,
    /// Last stage reached or target met while open: the UI offers to complete it.
    pub suggest_complete: bool,
    pub attempts: u32,
    pub last_attempt_at: Option<String>,
    /// Show the stop guideline before recording an attempt.
    pub demanding: bool,
    /// Phase k of n, phases left, distance to the target and pace estimate.
    pub remaining: GoalRemaining,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct GoalDetail {
    pub summary: GoalSummary,
    pub stages: Vec<GoalStage>,
    pub milestones: Vec<MilestoneStatus>,
    /// Newest first.
    pub attempts: Vec<GoalAttempt>,
    /// Oldest first; includes target changes of a performance goal made anywhere.
    pub events: Vec<GoalEvent>,
    /// Values drawn in the chart (free: attempts with value; performance: results).
    pub series: Vec<SeriesPoint>,
    /// Catalog skill this goal was created from (description, level, source).
    pub skill_def: Option<SkillDef>,
    pub stop_text: Option<String>,
    /// Phases in order with their plan and what is left.
    pub phases: Vec<GoalPhaseView>,
    /// Address of the photos and videos of the attempts, without the id at the end.
    pub media_base: String,
    /// A body measurement (weight, waist…): it is measured, not practised, so there are no
    /// attempts and no stop guideline.
    pub measurement: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AttemptResult {
    pub attempt_id: u32,
    pub outcome: AttemptOutcome,
    pub detail: GoalDetail,
}

fn not_found() -> AppError {
    ValidationError::new("goal_id", "Objetivo no encontrado.").into()
}

fn closed() -> AppError {
    ValidationError::new(
        "status",
        "Este objetivo está completado o abandonado. Reábrelo para cambiarlo.",
    )
    .into()
}

fn fmt_num(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    format!("{r}")
}

/// Same destination as a dashboard card.
fn card_matches(c: &MetricCard, t: &TargetRef) -> bool {
    let source = match t.kind {
        TargetKind::Assessment => CardSource::Assessment,
        TargetKind::ExerciseE1rm => CardSource::Training,
    };
    c.source == source && c.ref_id == t.ref_id && c.side == t.side
}

/// Dashboard view of every series (period "all"), to share values with it.
pub(crate) struct Shared {
    cards: Vec<MetricCard>,
    active_targets: Vec<MetricTarget>,
    today: CivilDate,
}

impl Shared {
    fn card(&self, t: &TargetRef) -> Option<&MetricCard> {
        self.cards.iter().find(|c| card_matches(c, t))
    }

    /// Active target, with the starting value the dashboard works with.
    fn target(&self, t: &TargetRef) -> Option<&MetricTarget> {
        if let Some(s) = self.card(t).and_then(|c| c.target.as_ref()) {
            return Some(&s.target);
        }
        self.active_targets
            .iter()
            .find(|m| m.kind == t.kind && m.ref_id == t.ref_id && m.side == t.side)
    }
}

impl AppState {
    fn goal_catalog(&self) -> &'static GoalCatalog {
        GoalCatalog::bundled()
    }

    pub(crate) fn shared(&self, today: &str, offset: i32, now: &str) -> Result<Shared, AppError> {
        let dash = self.get_dashboard(PeriodKind::All, false, today, offset, now)?;
        let cards = dash
            .dimensions
            .into_iter()
            .flat_map(|d| d.subdimensions)
            .flat_map(|s| s.cards)
            .collect();
        Ok(Shared {
            cards,
            active_targets: self.db()?.active_targets()?,
            today: CivilDate::parse_local_today(today, now)?,
        })
    }

    pub(crate) fn open_goal_pub(&self, id: u32) -> Result<GoalRecord, AppError> {
        self.open_goal(id)
    }

    fn open_goal(&self, id: u32) -> Result<GoalRecord, AppError> {
        let g = self.db()?.goal(id)?.ok_or_else(not_found)?;
        if !g.status.is_open() {
            return Err(closed());
        }
        Ok(g)
    }

    fn target_name(&self, t: &TargetRef) -> Result<String, AppError> {
        match t.kind {
            TargetKind::Assessment => Ok(self.metric_spec(&t.ref_id, false)?.name),
            TargetKind::ExerciseE1rm => Ok(self
                .with_library(|lib| Ok(lib.exercise(&t.ref_id).map(|e| e.name.es.clone())))?
                .map(|n| format!("{n} (e1RM de entrenamiento)"))
                .unwrap_or_else(|| t.ref_id.clone())),
        }
    }

    /// Unit and direction of a performance destination.
    fn target_unit(&self, t: &TargetRef) -> Result<(DisplayUnit, Direction, Range), AppError> {
        match t.kind {
            TargetKind::Assessment => {
                let s = self.metric_spec(&t.ref_id, false)?;
                Ok((s.display_unit, s.direction, s.range_si))
            }
            TargetKind::ExerciseE1rm => Ok((
                DisplayUnit::Kg,
                Direction::HigherBetter,
                body_os_domain::dashboard::targets::E1RM_TARGET_RANGE,
            )),
        }
    }

    /// Goal on a body measurement: it is measured, not practised.
    pub(crate) fn is_measurement(&self, g: &GoalRecord) -> Result<bool, AppError> {
        Ok(match &g.target_ref {
            Some(t) if t.kind == TargetKind::Assessment => {
                self.metric_spec(&t.ref_id, false)?.category == MetricCategory::BodyComposition
            }
            _ => false,
        })
    }

    pub(crate) fn summarize(
        &self,
        g: GoalRecord,
        shared: &Shared,
    ) -> Result<(GoalSummary, Vec<MilestoneStatus>, Vec<SeriesPoint>), AppError> {
        let db = self.db()?;
        let attempts = db.goal_attempts(g.id)?;
        let last_attempt_at = attempts.first().map(|a| a.performed_at.clone());
        let n_attempts = attempts.len() as u32;
        let milestones = db.goal_milestones(g.id)?;
        let demanding = g
            .skill_id
            .as_deref()
            .and_then(|id| self.goal_catalog().skill(id))
            .is_some_and(|s| s.demanding);
        let open = g.status.is_open();
        let mut s = GoalSummary {
            display_unit: None,
            display_step_si: None,
            direction: None,
            target_name: None,
            has_active_target: false,
            start_si: None,
            current_si: None,
            target_si: None,
            due_date: g.due_date.clone(),
            progress_pct: None,
            state: TargetState::NoCurrent,
            skill: None,
            next_milestone_si: None,
            suggest_complete: false,
            attempts: n_attempts,
            last_attempt_at,
            demanding,
            remaining: GoalRemaining {
                current_phase: None,
                total_phases: 0,
                phases_left: 0,
                left_si: None,
                estimate: not_applicable(),
            },
            goal: g.clone(),
        };
        let mut series: Vec<SeriesPoint> = vec![];
        let mut ms_status = vec![];
        match g.kind {
            GoalKind::Skill => {
                let stages = db.goal_stages(g.id)?;
                let p = skill_progress(&stages);
                s.start_si = g.start_stages.map(f64::from);
                s.current_si = Some(f64::from(p.level_position.unwrap_or(0)));
                s.target_si = Some(f64::from(p.total));
                s.progress_pct = Some(p.progress_pct);
                s.state = if p.reached == p.total {
                    TargetState::Reached
                } else {
                    TargetState::InProgress
                };
                s.suggest_complete = open && p.reached == p.total && p.total > 0;
                s.skill = Some(p);
            }
            GoalKind::Free => {
                let f = g.free.ok_or_else(AppError::internal)?;
                let mut values: Vec<&GoalAttempt> =
                    attempts.iter().filter(|a| a.value_si.is_some()).collect();
                values.sort_by(|a, b| a.performed_at.cmp(&b.performed_at));
                series = values
                    .iter()
                    .map(|a| SeriesPoint {
                        on: a.performed_on.clone(),
                        at: a.performed_at.clone(),
                        value: a.value_si.unwrap_or_default(),
                        estimated: false,
                    })
                    .collect();
                let current = values.last().and_then(|a| a.value_si).or(Some(f.start_si));
                let (pct, state) = numeric_progress(f.start_si, f.target_si, current, f.direction);
                s.display_unit = Some(f.unit);
                s.direction = Some(f.direction);
                s.start_si = Some(f.start_si);
                s.current_si = current;
                s.target_si = Some(f.target_si);
                s.progress_pct = pct;
                s.state = state;
                s.suggest_complete = open && state == TargetState::Reached;
                let pts: Vec<(String, f64)> =
                    series.iter().map(|p| (p.at.clone(), p.value)).collect();
                ms_status = milestone_statuses(&milestones, &pts, f.direction);
            }
            GoalKind::Performance => {
                let t = g.target_ref.clone().ok_or_else(AppError::internal)?;
                let (unit, metric_dir, _) = self.target_unit(&t)?;
                s.display_unit = Some(unit);
                s.target_name = Some(self.target_name(&t)?);
                let card = shared.card(&t);
                if let Some(c) = card {
                    series = c.points.clone();
                    s.display_step_si = Some(c.display_step_si);
                    s.current_si = c.current.as_ref().map(|p| p.value);
                }
                let active = shared.target(&t);
                s.has_active_target = active.is_some();
                if let Some(mt) = active {
                    s.target_si = Some(mt.value_si);
                    s.start_si = mt.baseline_si;
                    s.due_date = mt.due_date.clone();
                    // The dashboard computed this status for the same target.
                    match card.and_then(|c| c.target.as_ref()) {
                        Some(ts) => {
                            s.progress_pct = ts.progress_pct;
                            s.state = ts.state;
                        }
                        None => s.state = TargetState::NoCurrent,
                    }
                    let dir = match (metric_dir, mt.baseline_si) {
                        (Direction::Neutral, Some(b)) if mt.value_si < b => Direction::LowerBetter,
                        (Direction::Neutral, _) => Direction::HigherBetter,
                        (d, _) => d,
                    };
                    s.direction = Some(dir);
                    let pts: Vec<(String, f64)> =
                        series.iter().map(|p| (p.at.clone(), p.value)).collect();
                    ms_status = milestone_statuses(&milestones, &pts, dir);
                } else {
                    s.due_date = None;
                    s.direction = Some(metric_dir);
                }
                s.suggest_complete = open && s.state == TargetState::Reached;
            }
        }
        s.next_milestone_si = ms_status
            .iter()
            .find(|m| m.reached_at.is_none())
            .map(|m| m.milestone.value_si);
        let stages = if g.kind == GoalKind::Skill {
            db.goal_stages(g.id)?
        } else {
            vec![]
        };
        let phases = phases_of(&s, &stages, &attempts, &ms_status);
        s.remaining = remaining_of(&s, &phases, shared.today);
        Ok((s, ms_status, series))
    }

    pub fn list_goals(
        &self,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<Vec<GoalSummary>, AppError> {
        let shared = self.shared(today, utc_offset_min, now)?;
        let mut out = Vec::new();
        for g in self.db()?.list_goals()? {
            out.push(self.summarize(g, &shared)?.0);
        }
        // Priority first, then the nearest due date, then the oldest.
        out.sort_by(|a, b| {
            a.goal
                .priority
                .rank()
                .cmp(&b.goal.priority.rank())
                .then_with(|| match (&a.due_date, &b.due_date) {
                    (Some(x), Some(y)) => x.cmp(y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                })
                .then_with(|| a.goal.id.cmp(&b.goal.id))
        });
        Ok(out)
    }

    pub fn get_goal(
        &self,
        goal_id: u32,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let g = self.db()?.goal(goal_id)?.ok_or_else(not_found)?;
        let shared = self.shared(today, utc_offset_min, now)?;
        self.goal_detail(g, &shared)
    }

    fn goal_detail(&self, g: GoalRecord, shared: &Shared) -> Result<GoalDetail, AppError> {
        let db = self.db()?;
        let stages = db.goal_stages(g.id)?;
        let mut attempts = db.goal_attempts(g.id)?;
        if let Some(dir) = &self.media_dir {
            for a in &mut attempts {
                for m in &mut a.media {
                    m.available = self.media_path(dir, m.id)?.is_some_and(|p| p.is_file());
                }
            }
        }
        let mut events = db.goal_events(g.id)?;
        if let (GoalKind::Performance, Some(t)) = (g.kind, &g.target_ref) {
            // Target changes made in Goals or in the dashboard, derived from the
            // target history so both places stay in step.
            let history = db.targets_for(t.kind, &t.ref_id, t.side)?;
            for pair in history.windows(2) {
                if pair[1].created_at >= g.created_at {
                    events.push(GoalEvent {
                        id: 0,
                        at: pair[1].created_at.clone(),
                        kind: GoalEventKind::TargetChanged,
                        label: None,
                        from: Some(fmt_num(pair[0].value_si)),
                        to: Some(fmt_num(pair[1].value_si)),
                    });
                }
            }
            events.sort_by(|a, b| a.at.cmp(&b.at));
        }
        let skill_def = g
            .skill_id
            .as_deref()
            .and_then(|id| self.goal_catalog().skill(id))
            .cloned();
        let (summary, milestones, series) = self.summarize(g.clone(), shared)?;
        let phase_list = phases_of(&summary, &stages, &attempts, &milestones);
        let phases = self.phase_views(&g, &stages, phase_list)?;
        let measurement = self.is_measurement(&g)?;
        Ok(GoalDetail {
            phases,
            measurement,
            media_base: format!(
                "{MEDIA_SCHEME}://localhost/{}/",
                self.media_token.as_deref().unwrap_or("-")
            ),
            stop_text: (summary.demanding
                || (summary.goal.kind == GoalKind::Performance && !measurement))
                .then(|| STOP_TEXT.to_string()),
            summary,
            stages,
            milestones,
            attempts,
            events,
            series,
            skill_def,
        })
    }

    fn check_target_ref(&self, t: &TargetRef) -> Result<(), AppError> {
        match t.kind {
            TargetKind::Assessment => {
                let spec = self.metric_spec(&t.ref_id, true)?;
                if (t.side != Side::None) != spec.per_side {
                    return Err(ValidationError::new(
                        "side",
                        if spec.per_side {
                            "Elige el lado del objetivo."
                        } else {
                            "Esta métrica no se mide por lado."
                        },
                    )
                    .into());
                }
            }
            TargetKind::ExerciseE1rm => {
                let known = self.with_library(|lib| Ok(lib.exercise(&t.ref_id).is_some()))?;
                if !known || t.side != Side::None {
                    return Err(ValidationError::new("ref_id", "Ejercicio desconocido.").into());
                }
            }
        }
        Ok(())
    }

    pub fn create_goal(
        &self,
        input: GoalInput,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let day = CivilDate::parse_local_today(today, now)?;
        let title = check_title(&input.title)?;
        let db = self.db()?;
        let mut new = NewGoal {
            kind: input.kind,
            title,
            category: input.category,
            skill_id: None,
            target_ref: None,
            free: None,
            start_stages: None,
            due_date: None,
            priority: input.priority,
        };
        let mut stages: Vec<StageInput> = vec![];
        let mut initial = 0;
        let mut milestones: Vec<f64> = vec![];
        match input.kind {
            GoalKind::Skill => {
                if !input.milestones.is_empty()
                    || input.target_ref.is_some()
                    || input.free.is_some()
                {
                    return Err(ValidationError::new(
                        "kind",
                        "Una habilidad usa sus etapas como hitos.",
                    )
                    .into());
                }
                let raw = match input.skill_id.as_deref() {
                    Some(id) => {
                        let def = self.goal_catalog().skill(id).ok_or_else(|| {
                            ValidationError::new("skill_id", "Habilidad desconocida.")
                        })?;
                        new.skill_id = Some(def.id.clone());
                        new.category = def.category.into();
                        if input.stages.is_empty() {
                            def.stages
                                .iter()
                                .map(|s| StageInput {
                                    id: None,
                                    name: s.name.es.clone(),
                                    criterion: s.criterion,
                                })
                                .collect()
                        } else {
                            input.stages
                        }
                    }
                    None => {
                        if input.category == GoalCategory::Performance {
                            return Err(ValidationError::new(
                                "category",
                                "Elige calistenia, movilidad, movimiento u otra.",
                            )
                            .into());
                        }
                        input.stages
                    }
                };
                if raw.iter().any(|s| s.id.is_some()) {
                    return Err(ValidationError::new("stages", "Etapa no válida.").into());
                }
                stages = check_stages(raw)?;
                if input.initial_reached as usize > stages.len() {
                    return Err(ValidationError::new(
                        "initial_reached",
                        "Etapa inicial no válida.",
                    )
                    .into());
                }
                initial = input.initial_reached;
                new.start_stages = Some(initial);
                new.due_date = check_due_date(input.due_date, day)?;
            }
            GoalKind::Free => {
                let f = input
                    .free
                    .ok_or_else(|| {
                        ValidationError::new("free", "Faltan los valores del objetivo.")
                    })?
                    .validate()?;
                milestones = check_milestones(input.milestones, f.start_si, f.target_si)?;
                new.free = Some(f);
                new.due_date = check_due_date(input.due_date, day)?;
            }
            GoalKind::Performance => {
                let t = input
                    .target_ref
                    .ok_or_else(|| ValidationError::new("target_ref", "Elige una métrica."))?;
                self.check_target_ref(&t)?;
                let duplicate = db.list_goals()?.into_iter().any(|g| {
                    g.status.is_open()
                        && g.kind == GoalKind::Performance
                        && g.target_ref.as_ref() == Some(&t)
                });
                if duplicate {
                    return Err(ValidationError::new(
                        "target_ref",
                        "Ya tienes un objetivo abierto para esta métrica.",
                    )
                    .into());
                }
                let active = db
                    .active_targets()?
                    .into_iter()
                    .find(|m| m.kind == t.kind && m.ref_id == t.ref_id && m.side == t.side);
                let target = match (input.target_value_si, active) {
                    (Some(v), _) => self.save_metric_target(
                        TargetInput {
                            kind: t.kind,
                            ref_id: t.ref_id.clone(),
                            side: t.side,
                            value_si: v,
                            due_date: input.due_date,
                        },
                        today,
                        now,
                    )?,
                    // An existing target of the dashboard is reused as is.
                    (None, Some(m)) => m,
                    (None, None) => {
                        return Err(ValidationError::new("target", "Fija el valor objetivo.").into())
                    }
                };
                if !input.milestones.is_empty() {
                    let base = target.baseline_si.ok_or_else(|| {
                        ValidationError::new(
                            "milestones",
                            "Sin un resultado previo no hay punto de partida para los hitos.",
                        )
                    })?;
                    milestones = check_milestones(input.milestones, base, target.value_si)?;
                }
                new.category = GoalCategory::Performance;
                new.target_ref = Some(t);
            }
        }
        let id = db.create_goal(&new, &stages, initial, &milestones, now)?;
        // The goal exists already; a failed copy is retried at the next start.
        if let Err(e) = self.seed_goal_plan(id, now) {
            eprintln!("goal plan seed failed for goal {id}: {e:?}");
        }
        self.get_goal(id, today, utc_offset_min, now)
    }

    pub fn update_goal(
        &self,
        goal_id: u32,
        input: GoalDetailsInput,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let g = self.open_goal(goal_id)?;
        let day = CivilDate::parse_local_today(today, now)?;
        let title = check_title(&input.title)?;
        let mut events = vec![];
        let mut changed = vec![];
        if title != g.title {
            changed.push("título");
        }
        if input.priority != g.priority {
            changed.push("prioridad");
        }
        let mut free_target = None;
        let mut due = None;
        match g.kind {
            GoalKind::Skill => {
                if input.target_si.is_some() {
                    return Err(ValidationError::new(
                        "target",
                        "El objetivo de una habilidad es su última etapa.",
                    )
                    .into());
                }
                due = check_due_date(input.due_date, day)?;
            }
            GoalKind::Free => {
                let f = g.free.ok_or_else(AppError::internal)?;
                if let Some(t) = input.target_si.filter(|t| *t != f.target_si) {
                    let nf = body_os_domain::goals::FreeTarget { target_si: t, ..f }.validate()?;
                    // Milestones must stay between start and the new target.
                    let ms: Vec<f64> = self
                        .db()?
                        .goal_milestones(goal_id)?
                        .iter()
                        .map(|m| m.value_si)
                        .collect();
                    check_milestones(ms, nf.start_si, nf.target_si)?;
                    events.push(
                        NewEvent::new(GoalEventKind::TargetChanged)
                            .change(Some(fmt_num(f.target_si)), Some(fmt_num(t))),
                    );
                    free_target = Some(t);
                }
                due = check_due_date(input.due_date, day)?;
            }
            GoalKind::Performance => {
                let t = g.target_ref.clone().ok_or_else(AppError::internal)?;
                let active = self
                    .db()?
                    .active_targets()?
                    .into_iter()
                    .find(|m| m.kind == t.kind && m.ref_id == t.ref_id && m.side == t.side);
                let new_due = input.due_date.clone().filter(|d| !d.is_empty());
                let value = input.target_si.or(active.as_ref().map(|m| m.value_si));
                let differs = match &active {
                    Some(m) => Some(m.value_si) != value || m.due_date != new_due,
                    None => value.is_some(),
                };
                if differs {
                    let v = value
                        .ok_or_else(|| ValidationError::new("target", "Fija el valor objetivo."))?;
                    // Same operation as in the dashboard: archive and create.
                    self.save_metric_target(
                        TargetInput {
                            kind: t.kind,
                            ref_id: t.ref_id.clone(),
                            side: t.side,
                            value_si: v,
                            due_date: new_due,
                        },
                        today,
                        now,
                    )?;
                }
            }
        }
        if due != g.due_date && g.kind != GoalKind::Performance {
            changed.push("fecha");
        }
        if !changed.is_empty() {
            events.push(NewEvent::new(GoalEventKind::DetailsChanged).label(changed.join(", ")));
        }
        self.db()?.update_goal_details(
            goal_id,
            &DetailsUpdate {
                title: &title,
                priority: input.priority,
                due_date: due.as_deref(),
                target_si: free_target,
            },
            &events,
            now,
        )?;
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn set_goal_stages(
        &self,
        goal_id: u32,
        stages: Vec<StageInput>,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let g = self.open_goal(goal_id)?;
        if g.kind != GoalKind::Skill {
            return Err(
                ValidationError::new("stages", "Solo las habilidades tienen etapas.").into(),
            );
        }
        let stages = check_stages(stages)?;
        let current = self.db()?.goal_stages(goal_id)?;
        let mut seen = std::collections::BTreeSet::new();
        for id in stages.iter().filter_map(|s| s.id) {
            if !current.iter().any(|c| c.id == id) || !seen.insert(id) {
                return Err(ValidationError::new("stages", "Etapa no válida.").into());
            }
        }
        if current
            .iter()
            .any(|c| c.reached_at.is_some() && !seen.contains(&c.id))
        {
            return Err(
                ValidationError::new("stages", "No puedes quitar una etapa ya lograda.").into(),
            );
        }
        self.db()?.replace_goal_stages(goal_id, &stages, now)?;
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn set_goal_milestones(
        &self,
        goal_id: u32,
        values: Vec<f64>,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let g = self.open_goal(goal_id)?;
        let (start, target) = match g.kind {
            GoalKind::Skill => {
                return Err(ValidationError::new(
                    "milestones",
                    "Una habilidad usa sus etapas como hitos.",
                )
                .into())
            }
            GoalKind::Free => {
                let f = g.free.ok_or_else(AppError::internal)?;
                (f.start_si, f.target_si)
            }
            GoalKind::Performance => {
                let t = g.target_ref.clone().ok_or_else(AppError::internal)?;
                let shared = self.shared(today, utc_offset_min, now)?;
                let m = shared
                    .target(&t)
                    .ok_or_else(|| ValidationError::new("milestones", "Sin target activo."))?;
                let base = m.baseline_si.ok_or_else(|| {
                    ValidationError::new(
                        "milestones",
                        "Sin un resultado previo no hay punto de partida para los hitos.",
                    )
                })?;
                (base, m.value_si)
            }
        };
        let values = check_milestones(values, start, target)?;
        let label = values
            .iter()
            .map(|v| fmt_num(*v))
            .collect::<Vec<_>>()
            .join(" · ");
        self.db()?
            .replace_goal_milestones(goal_id, &values, &label, now)?;
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn set_goal_status(
        &self,
        goal_id: u32,
        status: GoalStatus,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let g = self.db()?.goal(goal_id)?.ok_or_else(not_found)?;
        if !g.status.can_change_to(status) {
            return Err(ValidationError::new("status", "Cambio de estado no permitido.").into());
        }
        if !self.db()?.set_goal_status(goal_id, g.status, status, now)? {
            return Err(
                ValidationError::new("status", "El objetivo cambió; vuelve a cargarlo.").into(),
            );
        }
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn set_stage_reached(
        &self,
        goal_id: u32,
        stage_id: u32,
        reached: bool,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        self.open_goal(goal_id)?;
        let current = self.db()?.goal_stages(goal_id)?;
        let stage = current
            .iter()
            .find(|s| s.id == stage_id)
            .ok_or_else(|| ValidationError::new("stage_id", "Etapa no válida."))?;
        if stage.reached_at.is_some() != reached {
            self.db()?
                .set_stage_reached(goal_id, stage_id, reached.then_some(now), now)?;
        }
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    pub fn record_goal_attempt(
        &self,
        input: GoalAttemptInput,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<AttemptResult, AppError> {
        let input = input.validate(now)?;
        let g = self.open_goal(input.goal_id)?;
        let (outcome, label, practice) = match g.kind {
            GoalKind::Skill => {
                let stages = self.db()?.goal_stages(g.id)?;
                let stage = input
                    .stage_id
                    .and_then(|id| stages.iter().find(|s| s.id == id))
                    .ok_or_else(|| ValidationError::new("stage_id", "Elige una etapa."))?;
                check_attempt_value(GoalKind::Skill, input.value_si, None)?;
                let o = evaluate_attempt(
                    stage.criterion.as_ref(),
                    input.success,
                    input.duration_s,
                    input.value_si,
                );
                (o, stage.name.clone(), false)
            }
            kind => {
                if input.stage_id.is_some() {
                    return Err(
                        ValidationError::new("stage_id", "Este objetivo no tiene etapas.").into(),
                    );
                }
                let range = match kind {
                    GoalKind::Free => free_unit_range(g.free.ok_or_else(AppError::internal)?.unit),
                    _ => {
                        let t = g.target_ref.clone().ok_or_else(AppError::internal)?;
                        Some(self.target_unit(&t)?.2)
                    }
                };
                check_attempt_value(kind, input.value_si, range)?;
                let label = match (kind, input.value_si) {
                    (GoalKind::Performance, _) => "Práctica".to_string(),
                    (_, Some(v)) => fmt_num(v),
                    _ => "Intento".to_string(),
                };
                (
                    AttemptOutcome {
                        reaches_stage: false,
                        unmet: None,
                    },
                    label,
                    kind == GoalKind::Performance,
                )
            }
        };
        let id =
            self.db()?
                .insert_goal_attempt(&input, practice, outcome.reaches_stage, &label, now)?;
        Ok(AttemptResult {
            attempt_id: id,
            outcome,
            detail: self.get_goal(g.id, today, utc_offset_min, now)?,
        })
    }

    pub fn delete_goal_attempt(
        &self,
        attempt_id: u32,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let goal_id = self
            .db()?
            .goal_attempt_goal(attempt_id)?
            .ok_or_else(|| ValidationError::new("attempt_id", "Intento no encontrado."))?;
        self.open_goal(goal_id)?;
        let files = self
            .db()?
            .delete_goal_attempt(attempt_id, "Intento", now)?
            .unwrap_or_default();
        self.remove_media_files(&files);
        self.get_goal(goal_id, today, utc_offset_min, now)
    }

    /// Removes leftovers of interrupted imports or deletions: `.part` files and stored
    /// names without a database row. Runs once at startup; only touches files whose
    /// name matches the app's own naming scheme.
    pub fn clean_media_dir(&self) {
        let (Some(dir), Ok(db)) = (&self.media_dir, self.db()) else {
            return;
        };
        let Ok(known) = db.media_file_names() else {
            return;
        };
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let base = name.strip_suffix(".part").unwrap_or(&name);
            let orphan = is_stored_name(base) && (name.ends_with(".part") || !known.contains(base));
            if orphan && e.file_type().is_ok_and(|t| t.is_file()) {
                if let Err(err) = fs::remove_file(e.path()) {
                    eprintln!("[body-os] cannot remove orphan media: {err}");
                }
            }
        }
    }

    fn remove_media_files(&self, names: &[String]) {
        let Some(dir) = &self.media_dir else { return };
        for n in names.iter().filter(|n| is_stored_name(n)) {
            if let Err(e) = fs::remove_file(dir.join(n)) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("[body-os] cannot remove media file: {e}");
                }
            }
        }
    }

    /// Path of a registered media file, only inside the media folder.
    fn media_path(&self, dir: &Path, media_id: u32) -> Result<Option<PathBuf>, AppError> {
        Ok(self
            .db()?
            .media_file(media_id)?
            .filter(|f| is_stored_name(&f.file_name))
            .map(|f| dir.join(f.file_name)))
    }

    /// Checks the attempt can take one more file. Returns its goal id.
    fn media_slot(&self, attempt_id: u32) -> Result<u32, AppError> {
        let goal_id = self
            .db()?
            .goal_attempt_goal(attempt_id)?
            .ok_or_else(|| ValidationError::new("attempt_id", "Intento no encontrado."))?;
        self.open_goal(goal_id)?;
        if self.db()?.count_attempt_media(attempt_id)? >= MAX_MEDIA_PER_ATTEMPT {
            return Err(
                ValidationError::new("media", "Como máximo 5 fotos o vídeos por intento.").into(),
            );
        }
        Ok(goal_id)
    }

    /// Copies a file chosen in the native dialog into the media folder: type by
    /// signature, size limit, streaming copy to a `.part` file that is synced and
    /// renamed, removed on any failure. The source path never comes from the WebView.
    pub fn import_media(
        &self,
        attempt_id: u32,
        source: &Path,
        random: [u8; 16],
        now: &str,
    ) -> Result<GoalMedia, AppError> {
        self.media_slot(attempt_id)?;
        let dir = self.media_dir.as_ref().ok_or_else(AppError::internal)?;
        let io = |e: std::io::Error| {
            eprintln!("[body-os] media import: {e}");
            AppError::from(ValidationError::new(
                "media",
                "No se ha podido leer el archivo.",
            ))
        };
        let mut src = File::open(source).map_err(io)?;
        let meta = src.metadata().map_err(io)?;
        if !meta.is_file() {
            return Err(unsupported().into());
        }
        let mut head = [0u8; SNIFF_BYTES];
        let n = read_up_to(&mut src, &mut head).map_err(io)?;
        let t = sniff(&head[..n]).ok_or_else(unsupported)?;
        check_size(t, meta.len())?;
        src.seek(SeekFrom::Start(0)).map_err(io)?;
        fs::create_dir_all(dir).map_err(io)?;
        let name = stored_name(random, t);
        let final_path = dir.join(&name);
        let part = dir.join(format!("{name}.part"));
        let copied = (|| -> std::io::Result<u64> {
            let mut out = File::create(&part)?;
            // Never copy more than the limit, even if the file grows meanwhile.
            let n = std::io::copy(&mut (&mut src).take(t.max_bytes() + 1), &mut out)?;
            out.flush()?;
            out.sync_all()?;
            Ok(n)
        })();
        let size = match copied {
            Ok(n) if n > 0 && n <= t.max_bytes() => n,
            Ok(n) => {
                let _ = fs::remove_file(&part);
                check_size(t, n)?;
                return Err(AppError::internal());
            }
            Err(e) => {
                let _ = fs::remove_file(&part);
                return Err(io(e));
            }
        };
        if let Err(e) = fs::rename(&part, &final_path) {
            let _ = fs::remove_file(&part);
            return Err(io(e));
        }
        match self.db()?.insert_goal_media(
            attempt_id,
            t.mime(),
            &name,
            size,
            MAX_MEDIA_PER_ATTEMPT,
            now,
        ) {
            Ok(None) => {
                // The limit is checked again inside the transaction (race-free).
                let _ = fs::remove_file(&final_path);
                Err(
                    ValidationError::new("media", "Como máximo 5 fotos o vídeos por intento.")
                        .into(),
                )
            }
            Ok(Some(id)) => Ok(GoalMedia {
                id,
                attempt_id,
                kind: t.kind(),
                mime: t.mime().into(),
                size_bytes: size,
                created_at: now.into(),
                available: true,
            }),
            Err(e) => {
                let _ = fs::remove_file(&final_path);
                Err(e.into())
            }
        }
    }

    pub fn delete_goal_media(
        &self,
        media_id: u32,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<GoalDetail, AppError> {
        let f = self
            .db()?
            .media_file(media_id)?
            .ok_or_else(|| ValidationError::new("media_id", "Archivo no encontrado."))?;
        self.open_goal(f.goal_id)?;
        if let Some(name) = self.db()?.delete_goal_media(media_id, now)? {
            self.remove_media_files(&[name]);
        }
        self.get_goal(f.goal_id, today, utc_offset_min, now)
    }

    /// Handler of `bodyos-media://localhost/<token>/<id>` and `/clip/<exercise id>/clip.mp4`:
    /// only GET, only embedded clips or numeric ids of registered files inside the media
    /// folder, and those only with the token of this run; 206 for byte ranges.
    pub fn serve_media(&self, method: &str, path: &str, range: Option<&str>) -> MediaResponse {
        if method != "GET" {
            return MediaResponse::status(405);
        }
        if let Some(video) = serve_clip(path, range).or_else(|| serve_recipe_video(path, range)) {
            return video;
        }
        let private = self
            .media_token
            .as_deref()
            .and_then(|t| path.strip_prefix('/')?.strip_prefix(t));
        if let Some(source) = private.and_then(|p| p.strip_prefix("/video/")) {
            return self.serve_source_video(source, range);
        }
        let own = private.and_then(parse_media_path);
        let (Some(id), Some(dir)) = (own, self.media_dir.as_ref()) else {
            return MediaResponse::status(404);
        };
        let Ok(Some(f)) = self.db().and_then(|db| Ok(db.media_file(id)?)) else {
            return MediaResponse::status(404);
        };
        let Some(t) = MediaType::from_mime(&f.media.mime) else {
            return MediaResponse::status(404);
        };
        if !is_stored_name(&f.file_name) {
            return MediaResponse::status(404);
        }
        let Ok(mut file) = File::open(dir.join(&f.file_name)) else {
            return MediaResponse::status(404);
        };
        let Ok(len) = file.metadata().map(|m| m.len()) else {
            return MediaResponse::status(404);
        };
        ranged(t.mime(), len, range, |start, count| {
            read_chunk(&mut file, start, count)
        })
    }
}

pub(crate) fn read_chunk(file: &mut File, start: u64, count: usize) -> Option<Vec<u8>> {
    let mut body = vec![0u8; count];
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut body).ok()?;
    Some(body)
}

fn read_up_to(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

pub fn random_name_bytes() -> Result<[u8; 16], AppError> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|_| AppError::internal())?;
    Ok(b)
}

#[tauri::command]
pub fn get_goal_catalog() -> GoalCatalog {
    GoalCatalog::bundled().clone()
}

#[tauri::command]
pub fn list_goals(
    state: State<'_, AppState>,
    today: String,
    utc_offset_min: i32,
) -> Result<Vec<GoalSummary>, AppError> {
    state.list_goals(&today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn get_goal(
    state: State<'_, AppState>,
    goal_id: u32,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.get_goal(goal_id, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn create_goal(
    state: State<'_, AppState>,
    input: GoalInput,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.create_goal(input, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn update_goal(
    state: State<'_, AppState>,
    goal_id: u32,
    input: GoalDetailsInput,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.update_goal(goal_id, input, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn set_goal_stages(
    state: State<'_, AppState>,
    goal_id: u32,
    stages: Vec<StageInput>,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.set_goal_stages(goal_id, stages, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn set_goal_milestones(
    state: State<'_, AppState>,
    goal_id: u32,
    values: Vec<f64>,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.set_goal_milestones(goal_id, values, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn set_goal_status(
    state: State<'_, AppState>,
    goal_id: u32,
    status: GoalStatus,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.set_goal_status(goal_id, status, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn set_stage_reached(
    state: State<'_, AppState>,
    goal_id: u32,
    stage_id: u32,
    reached: bool,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.set_stage_reached(
        goal_id,
        stage_id,
        reached,
        &today,
        utc_offset_min,
        &now_utc(),
    )
}

#[tauri::command]
pub fn record_goal_attempt(
    state: State<'_, AppState>,
    input: GoalAttemptInput,
    today: String,
    utc_offset_min: i32,
) -> Result<AttemptResult, AppError> {
    state.record_goal_attempt(input, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn delete_goal_attempt(
    state: State<'_, AppState>,
    attempt_id: u32,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.delete_goal_attempt(attempt_id, &today, utc_offset_min, &now_utc())
}

static IMPORT_BUSY: AtomicBool = AtomicBool::new(false);

/// Holds the single import slot until dropped.
struct ImportGuard;

impl ImportGuard {
    fn acquire() -> Option<Self> {
        IMPORT_BUSY
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| ImportGuard)
    }
}

impl Drop for ImportGuard {
    fn drop(&mut self) {
        IMPORT_BUSY.store(false, Ordering::SeqCst);
    }
}

/// Opens the native file dialog from Rust (async command: the blocking dialog must not
/// run on the main thread) and imports the chosen file. `None` when cancelled.
#[tauri::command]
pub async fn attach_goal_media(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    attempt_id: u32,
) -> Result<Option<GoalMedia>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    // One import at a time: a second request while the dialog is open is refused.
    let Some(_busy) = ImportGuard::acquire() else {
        return Err(ValidationError::new("media", "Ya hay un archivo en proceso.").into());
    };
    // Fail before showing the dialog when the attempt cannot take a file.
    state.media_slot(attempt_id)?;
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Añadir foto o vídeo")
        .add_filter("Foto o vídeo", DIALOG_EXTENSIONS)
        .blocking_pick_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_| AppError::from(unsupported()))?;
    state
        .import_media(attempt_id, &path, random_name_bytes()?, &now_utc())
        .map(Some)
}

#[tauri::command]
pub fn delete_goal_media(
    state: State<'_, AppState>,
    media_id: u32,
    today: String,
    utc_offset_min: i32,
) -> Result<GoalDetail, AppError> {
    state.delete_goal_media(media_id, &today, utc_offset_min, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::tests::train;
    use crate::media::MAX_CHUNK;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::assessment::result::{
        AttemptInput as TestAttempt, Conditions, ResultInput, SideInput,
    };
    use body_os_domain::assessment::MeasurementSource;
    use body_os_domain::goals::phases::PhaseState;
    use body_os_domain::goals::{Criterion, CriterionKind, FreeTarget, GoalPriority, MediaKind};
    use body_os_domain::profile::GoalId;

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn state() -> AppState {
        state_with_profile(GoalId::Strength, 5400)
    }

    fn with_media() -> (AppState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let s = state().with_media_dir(dir.path().join("goal-media"));
        (s, dir)
    }

    fn base(kind: GoalKind, title: &str) -> GoalInput {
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

    fn l_sit(s: &AppState) -> GoalDetail {
        let mut i = base(GoalKind::Skill, "L-sit");
        i.skill_id = Some("l-sit".into());
        i.initial_reached = 2;
        s.create_goal(i, TODAY, 60, NOW).unwrap()
    }

    fn attempt(goal: u32, stage: Option<u32>) -> GoalAttemptInput {
        GoalAttemptInput {
            goal_id: goal,
            stage_id: stage,
            performed_at: "2026-12-10T11:00:00Z".into(),
            performed_on: TODAY.into(),
            success: true,
            value_si: None,
            duration_s: None,
            notes: None,
        }
    }

    fn record(s: &AppState, metric: &str, v: f64) {
        record_on(s, metric, "2026-12-01", v);
    }

    fn record_on(s: &AppState, metric: &str, on: &str, v: f64) {
        s.submit_readiness_check(on.into(), vec![], &format!("{on}T08:00:00Z"))
            .ok();
        s.record_assessment_result(
            ResultInput {
                metric_id: metric.into(),
                performed_at: format!("{on}T09:00:00Z"),
                performed_on: on.into(),
                measurement_source: MeasurementSource::Field,
                sides: vec![SideInput {
                    side: Side::None,
                    attempts: vec![TestAttempt {
                        value: Some(v),
                        valid: true,
                        ..Default::default()
                    }],
                }],
                body_mass_kg: None,
                external_load_kg: None,
                grip_type: None,
                timing_method: None,
                conditions: Conditions::default(),
            },
            on.into(),
            None,
            &format!("{on}T12:00:00Z"),
        )
        .unwrap();
    }

    #[test]
    fn skill_goal_copies_catalog_stages_and_shows_level() {
        let s = state();
        let d = l_sit(&s);
        assert_eq!(d.stages.len(), 6);
        assert_eq!(d.summary.goal.category, GoalCategory::Calisthenics);
        let p = d.summary.skill.as_ref().unwrap();
        assert_eq!(p.level_name.as_deref(), Some("Tuck L-sit"));
        assert_eq!(p.next_name.as_deref(), Some("L-sit con una pierna"));
        assert_eq!(d.summary.progress_pct, Some(33));
        assert!(d.skill_def.as_ref().unwrap().source.is_none());
        assert!(d.stop_text.is_none());
    }

    #[test]
    fn attempts_reach_stages_by_criterion() {
        let s = state();
        let d = l_sit(&s);
        let ten = d.stages[4].id; // L-sit de 10 segundos
        let mut a = attempt(d.summary.goal.id, Some(ten));
        a.duration_s = Some(7.0);
        let r = s.record_goal_attempt(a.clone(), TODAY, 60, NOW).unwrap();
        assert!(!r.outcome.reaches_stage);
        assert_eq!(r.outcome.unmet.as_ref().unwrap().required, 10.0);
        assert!(r.detail.stages[4].reached_at.is_none());
        a.duration_s = Some(11.0);
        a.notes = Some("codos bloqueados".into());
        let r = s.record_goal_attempt(a, TODAY, 60, NOW).unwrap();
        assert!(r.outcome.reaches_stage);
        assert_eq!(
            r.detail.stages[4].reached_at.as_deref(),
            Some("2026-12-10T11:00:00Z")
        );
        assert_eq!(r.detail.attempts.len(), 2);
        assert_eq!(
            r.detail.attempts[0].notes.as_deref(),
            Some("codos bloqueados")
        );
        // Without stage it is rejected for skills.
        assert!(s
            .record_goal_attempt(attempt(d.summary.goal.id, None), TODAY, 60, NOW)
            .is_err());
    }

    #[test]
    fn completed_goal_is_read_only_until_reopened() {
        let s = state();
        let id = l_sit(&s).summary.goal.id;
        let d = s
            .set_goal_status(id, GoalStatus::Completed, TODAY, 60, NOW)
            .unwrap();
        assert!(d.summary.goal.completed_at.is_some());
        let stage = d.stages[2].id;
        let e = s
            .record_goal_attempt(attempt(id, Some(stage)), TODAY, 60, NOW)
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("status"));
        assert!(s
            .set_goal_status(id, GoalStatus::Paused, TODAY, 60, NOW)
            .is_err());
        let d = s
            .set_goal_status(id, GoalStatus::Active, TODAY, 60, NOW)
            .unwrap();
        assert_eq!(d.summary.goal.status, GoalStatus::Active);
        assert!(s
            .record_goal_attempt(attempt(id, Some(stage)), TODAY, 60, NOW)
            .is_ok());
    }

    #[test]
    fn suggests_completing_when_last_stage_is_reached() {
        let s = state();
        let mut i = base(GoalKind::Skill, "Skin the cat");
        i.category = GoalCategory::Calisthenics;
        i.stages = vec![
            StageInput {
                id: None,
                name: "German hang".into(),
                criterion: None,
            },
            StageInput {
                id: None,
                name: "Skin the cat".into(),
                criterion: Some(Criterion {
                    kind: CriterionKind::Reps,
                    value: 3.0,
                }),
            },
        ];
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert_eq!(d.stages.len(), 2);
        let id = d.summary.goal.id;
        let d = s
            .set_stage_reached(id, d.stages[0].id, true, TODAY, 60, NOW)
            .unwrap();
        let mut a = attempt(id, Some(d.stages[1].id));
        a.value_si = Some(3.0);
        let r = s.record_goal_attempt(a, TODAY, 60, NOW).unwrap();
        assert!(r.detail.summary.suggest_complete);
        assert_eq!(r.detail.summary.goal.status, GoalStatus::Active);
    }

    #[test]
    fn custom_progression_rules() {
        let s = state();
        let d = l_sit(&s);
        let id = d.summary.goal.id;
        let mut stages: Vec<StageInput> = d
            .stages
            .iter()
            .map(|st| StageInput {
                id: Some(st.id),
                name: st.name.clone(),
                criterion: st.criterion,
            })
            .collect();
        stages.insert(
            2,
            StageInput {
                id: None,
                name: "Tuck L-sit en paralelas".into(),
                criterion: None,
            },
        );
        let d = s.set_goal_stages(id, stages, TODAY, 60, NOW).unwrap();
        assert_eq!(d.stages.len(), 7);
        assert_eq!(d.stages[2].name, "Tuck L-sit en paralelas");
        assert_eq!(
            GoalCatalog::bundled().skill("l-sit").unwrap().stages.len(),
            6
        );
        // Removing the reached "Support hold" is refused.
        let without: Vec<StageInput> = d
            .stages
            .iter()
            .skip(1)
            .map(|st| StageInput {
                id: Some(st.id),
                name: st.name.clone(),
                criterion: st.criterion,
            })
            .collect();
        let e = s.set_goal_stages(id, without, TODAY, 60, NOW).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("stages"));
        assert_eq!(s.get_goal(id, TODAY, 60, NOW).unwrap().stages.len(), 7);
    }

    #[test]
    fn free_goal_progress_and_milestones() {
        let s = state();
        let mut i = base(GoalKind::Free, "10 pull-ups");
        i.free = Some(FreeTarget {
            unit: DisplayUnit::Reps,
            direction: Direction::HigherBetter,
            start_si: 1.0,
            target_si: 10.0,
        });
        i.milestones = vec![3.0, 5.0, 8.0];
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert_eq!(d.summary.progress_pct, Some(0));
        let id = d.summary.goal.id;
        let mut a = attempt(id, None);
        a.value_si = Some(5.0);
        let r = s.record_goal_attempt(a, TODAY, 60, NOW).unwrap();
        let reached: Vec<bool> = r
            .detail
            .milestones
            .iter()
            .map(|m| m.reached_at.is_some())
            .collect();
        assert_eq!(reached, [true, true, false]);
        assert_eq!(r.detail.summary.next_milestone_si, Some(8.0));
        assert_eq!(r.detail.summary.progress_pct, Some(44));
        // Target change goes to the history.
        let d = s
            .update_goal(
                id,
                GoalDetailsInput {
                    title: "12 pull-ups".into(),
                    priority: GoalPriority::High,
                    due_date: None,
                    target_si: Some(12.0),
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap();
        assert_eq!(d.summary.target_si, Some(12.0));
        assert!(d
            .events
            .iter()
            .any(|e| e.kind == GoalEventKind::TargetChanged && e.to.as_deref() == Some("12")));
        // Out-of-range value for the unit.
        let mut bad = attempt(id, None);
        bad.value_si = Some(20_000.0);
        assert!(s.record_goal_attempt(bad, TODAY, 60, NOW).is_err());
    }

    #[test]
    fn empty_title_and_bad_dates_are_rejected() {
        let s = state();
        let mut i = base(GoalKind::Free, " ");
        i.free = Some(FreeTarget {
            unit: DisplayUnit::S,
            direction: Direction::HigherBetter,
            start_si: 60.0,
            target_si: 180.0,
        });
        assert_eq!(
            s.create_goal(i.clone(), TODAY, 60, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("title")
        );
        i.title = "Plancha 3 min".into();
        i.due_date = Some("2033-01-01".into());
        assert_eq!(
            s.create_goal(i.clone(), TODAY, 60, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("due_date")
        );
        i.due_date = None;
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert_eq!(
            (
                d.summary.start_si,
                d.summary.target_si,
                d.summary.progress_pct
            ),
            (Some(60.0), Some(180.0), Some(0))
        );
        assert!(s.list_goals(TODAY, 60, NOW).unwrap().len() == 1);
    }

    #[test]
    fn performance_goal_shares_the_dashboard_target() {
        let s = state();
        record(&s, "dead-hang", 40.0);
        // Target set first in the dashboard.
        s.save_metric_target(
            TargetInput {
                kind: TargetKind::Assessment,
                ref_id: "dead-hang".into(),
                side: Side::None,
                value_si: 60.0,
                due_date: None,
            },
            TODAY,
            NOW,
        )
        .unwrap();
        let mut i = base(GoalKind::Performance, "Dead hang 60 s");
        i.target_ref = Some(TargetRef {
            kind: TargetKind::Assessment,
            ref_id: "dead-hang".into(),
            side: Side::None,
        });
        let d = s.create_goal(i.clone(), TODAY, 60, NOW).unwrap();
        assert_eq!(s.db().unwrap().active_targets().unwrap().len(), 1);
        assert_eq!(d.summary.target_si, Some(60.0));
        assert_eq!(d.summary.start_si, Some(40.0));
        assert_eq!(d.summary.current_si, Some(40.0));
        assert_eq!(d.summary.progress_pct, Some(0));
        assert!(d.summary.has_active_target);
        // A second open goal for the same metric is refused.
        assert!(s.create_goal(i, TODAY, 60, NOW).is_err());
        let id = d.summary.goal.id;
        // Practice does not change the progress.
        let mut a = attempt(id, None);
        a.value_si = Some(55.0);
        let r = s.record_goal_attempt(a, TODAY, 60, NOW).unwrap();
        assert!(r.detail.attempts[0].practice);
        assert_eq!(r.detail.summary.current_si, Some(40.0));
        // Changing the target in the dashboard shows up in the goal and its history.
        s.save_metric_target(
            TargetInput {
                kind: TargetKind::Assessment,
                ref_id: "dead-hang".into(),
                side: Side::None,
                value_si: 50.0,
                due_date: None,
            },
            TODAY,
            "2026-12-10T12:30:00Z",
        )
        .unwrap();
        let d = s.get_goal(id, TODAY, 60, "2026-12-10T12:31:00Z").unwrap();
        assert_eq!(d.summary.target_si, Some(50.0));
        assert!(d
            .events
            .iter()
            .any(|e| e.kind == GoalEventKind::TargetChanged
                && e.from.as_deref() == Some("60")
                && e.to.as_deref() == Some("50")));
        // Performance attempts show the stop guideline (maximal efforts).
        assert!(d
            .stop_text
            .as_deref()
            .is_some_and(|t| t.contains("profesional")));
        // Changing the target from Goals is the same operation as in the dashboard.
        let d = s
            .update_goal(
                id,
                GoalDetailsInput {
                    title: "Dead hang 70 s".into(),
                    priority: GoalPriority::High,
                    due_date: None,
                    target_si: Some(70.0),
                },
                TODAY,
                60,
                "2026-12-10T12:40:00Z",
            )
            .unwrap();
        let active = s.db().unwrap().active_targets().unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].value_si, 70.0);
        assert_eq!(d.summary.target_si, Some(70.0));
        assert!(d
            .events
            .iter()
            .any(|e| e.kind == GoalEventKind::TargetChanged
                && e.from.as_deref() == Some("50")
                && e.to.as_deref() == Some("70")));
        assert!(d
            .events
            .iter()
            .any(|e| e.kind == GoalEventKind::DetailsChanged));
        // Archived without replacement: "Sin target activo".
        let t = s.db().unwrap().active_targets().unwrap()[0].id;
        s.archive_metric_target(t, NOW).unwrap();
        let d = s.get_goal(id, TODAY, 60, NOW).unwrap();
        assert!(!d.summary.has_active_target);
        assert_eq!(d.summary.target_si, None);
    }

    #[test]
    fn list_orders_by_priority_and_unmarking_a_stage_is_logged() {
        let s = state();
        let low = {
            let mut i = base(GoalKind::Skill, "Front lever");
            i.skill_id = Some("front-lever".into());
            i.priority = GoalPriority::Low;
            s.create_goal(i, TODAY, 60, NOW).unwrap()
        };
        let high = {
            let mut i = base(GoalKind::Skill, "Pull-up");
            i.skill_id = Some("pull-up".into());
            i.priority = GoalPriority::High;
            s.create_goal(i, TODAY, 60, NOW).unwrap()
        };
        let ids: Vec<u32> = s
            .list_goals(TODAY, 60, NOW)
            .unwrap()
            .iter()
            .map(|g| g.goal.id)
            .collect();
        assert_eq!(ids, vec![high.summary.goal.id, low.summary.goal.id]);
        // Marking and unmarking a stage by hand both stay in the history.
        let g = high.summary.goal.id;
        let st = high.stages[0].id;
        s.set_stage_reached(g, st, true, TODAY, 60, NOW).unwrap();
        let d = s
            .set_stage_reached(g, st, false, TODAY, 60, "2026-12-10T12:10:00Z")
            .unwrap();
        assert!(d.stages[0].reached_at.is_none());
        assert!(d
            .events
            .iter()
            .any(|e| e.kind == GoalEventKind::StageUnreached));
    }

    #[test]
    fn a_waist_goal_is_measured_not_practised_and_goes_down() {
        let s = state();
        record(&s, "waist-circumference", 90.0);
        let mut i = base(GoalKind::Performance, "Cintura");
        i.target_ref = Some(TargetRef {
            kind: TargetKind::Assessment,
            ref_id: "waist-circumference".into(),
            side: Side::None,
        });
        // No value of the app: the user has to write one.
        assert!(s.create_goal(i.clone(), TODAY, 60, NOW).is_err());
        i.target_value_si = Some(0.86);
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert!(d.measurement);
        assert_eq!(d.stop_text, None);
        assert_eq!(
            (d.summary.start_si, d.summary.target_si),
            (Some(0.90), Some(0.86))
        );
        assert_eq!(d.summary.progress_pct, Some(0));
    }

    #[test]
    fn a_waist_goal_without_measurements_starts_at_the_first_one() {
        let s = state();
        let mut i = base(GoalKind::Performance, "Cintura");
        i.target_ref = Some(TargetRef {
            kind: TargetKind::Assessment,
            ref_id: "waist-circumference".into(),
            side: Side::None,
        });
        i.target_value_si = Some(0.80);
        let id = s
            .create_goal(i, "2026-11-20", 60, "2026-11-20T10:00:00Z")
            .unwrap()
            .summary
            .goal
            .id;
        record_on(&s, "waist-circumference", "2026-11-21", 90.0);
        let d = s.get_goal(id, TODAY, 60, NOW).unwrap();
        assert_eq!(d.summary.start_si, Some(0.90));
        assert_eq!(d.summary.progress_pct, Some(0));
        assert_eq!(d.phases[0].phase.state, PhaseState::Current);
        assert!(!d.summary.suggest_complete);

        record_on(&s, "waist-circumference", "2026-12-05", 85.0);
        let d = s
            .set_goal_milestones(id, vec![0.84], TODAY, 60, NOW)
            .unwrap();
        assert_eq!(d.summary.progress_pct, Some(50));

        record_on(&s, "waist-circumference", "2026-12-08", 79.0);
        let d = s.get_goal(id, TODAY, 60, NOW).unwrap();
        assert!(d
            .phases
            .iter()
            .all(|p| p.phase.state == PhaseState::Reached));
        assert!(d.summary.suggest_complete);
    }

    #[test]
    fn a_deadlift_goal_starts_at_the_current_estimated_max() {
        let s = state();
        train(&s, "2026-12-07", "conventional-deadlift", 100.0, 3);
        let mut i = base(GoalKind::Performance, "Peso muerto");
        i.target_ref = Some(TargetRef {
            kind: TargetKind::ExerciseE1rm,
            ref_id: "conventional-deadlift".into(),
            side: Side::None,
        });
        i.target_value_si = Some(140.0);
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        let start = d.summary.start_si.unwrap();
        assert!(start > 100.0 && start < 140.0, "{start}");
        assert_eq!(d.summary.current_si, Some(start));
        assert_eq!(d.summary.remaining.left_si, Some(140.0 - start));
        assert!(!d.measurement);
    }

    #[test]
    fn performance_goal_creates_target_and_grip_needs_side() {
        let s = state();
        let mut i = base(GoalKind::Performance, "Prensión");
        i.target_ref = Some(TargetRef {
            kind: TargetKind::Assessment,
            ref_id: "grip-strength".into(),
            side: Side::None,
        });
        i.target_value_si = Some(50.0);
        assert_eq!(
            s.create_goal(i.clone(), TODAY, 60, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("side")
        );
        i.target_ref = Some(TargetRef {
            kind: TargetKind::Assessment,
            ref_id: "sprint-10m".into(),
            side: Side::None,
        });
        i.target_value_si = Some(1.80);
        i.due_date = Some("2027-03-30".into());
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert_eq!(d.summary.due_date.as_deref(), Some("2027-03-30"));
        assert_eq!(d.summary.goal.due_date, None);
        let t = &s.db().unwrap().active_targets().unwrap()[0];
        assert_eq!((t.ref_id.as_str(), t.value_si), ("sprint-10m", 1.80));
    }

    /// Path of a photo or video as the app asks for it.
    fn own(s: &AppState, id: u32) -> String {
        format!("/{}/{id}", s.media_token.as_deref().unwrap())
    }

    fn jpeg(dir: &Path, name: &str, size: usize) -> PathBuf {
        let p = dir.join(name);
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
        v.resize(size, 7);
        fs::write(&p, v).unwrap();
        p
    }

    #[test]
    fn media_import_serve_and_delete() {
        let (s, tmp) = with_media();
        let d = l_sit(&s);
        let r = s
            .record_goal_attempt(
                attempt(d.summary.goal.id, Some(d.stages[2].id)),
                TODAY,
                60,
                NOW,
            )
            .unwrap();
        let src = jpeg(tmp.path(), "Mi handstand Barcelona.jpg", 5000);
        let m = s.import_media(r.attempt_id, &src, [0x11; 16], NOW).unwrap();
        assert_eq!(
            (m.kind, m.mime.as_str(), m.size_bytes),
            (MediaKind::Photo, "image/jpeg", 5000)
        );
        let stored = tmp
            .path()
            .join("goal-media")
            .join(format!("{}.jpg", "11".repeat(16)));
        assert!(stored.is_file());
        let f = s.db().unwrap().media_file(m.id).unwrap().unwrap();
        assert!(!f.file_name.contains("Barcelona"));
        // No leftovers of the temporary copy.
        assert_eq!(
            fs::read_dir(tmp.path().join("goal-media")).unwrap().count(),
            1
        );

        let full = s.serve_media("GET", &own(&s, m.id), None);
        assert_eq!((full.status, full.body.len()), (200, 5000));
        let part = s.serve_media("GET", &own(&s, m.id), Some("bytes=0-1023"));
        assert_eq!((part.status, part.body.len()), (206, 1024));
        assert!(part
            .headers
            .contains(&("Content-Range", "bytes 0-1023/5000".into())));
        assert!(part
            .headers
            .contains(&("Content-Type", "image/jpeg".into())));
        assert_eq!(
            s.serve_media("GET", &own(&s, m.id), Some("bytes=9000-"))
                .status,
            416
        );
        assert_eq!(s.serve_media("GET", "/../../etc/passwd", None).status, 404);
        assert_eq!(s.serve_media("GET", &own(&s, 999), None).status, 404);
        // Without the token of this run, as a script of the tutorial player would ask.
        for guess in [
            format!("/{}", m.id),
            format!("/{}/{}", "0".repeat(32), m.id),
        ] {
            assert_eq!(s.serve_media("GET", &guess, None).status, 404, "{guess}");
        }
        assert_eq!(
            format!("{}{}", d.media_base, m.id),
            format!("bodyos-media://localhost{}", own(&s, m.id))
        );
        assert_eq!(s.serve_media("POST", &own(&s, m.id), None).status, 405);

        // File removed outside the app: "Archivo no disponible", record removable.
        fs::remove_file(&stored).unwrap();
        let d = s.get_goal(d.summary.goal.id, TODAY, 60, NOW).unwrap();
        assert!(!d.attempts[0].media[0].available);
        assert_eq!(s.serve_media("GET", &own(&s, m.id), None).status, 404);
        let d = s.delete_goal_media(m.id, TODAY, 60, NOW).unwrap();
        assert!(d.attempts[0].media.is_empty());
    }

    #[test]
    fn media_rejects_disguised_and_oversized_files_without_leftovers() {
        let (s, tmp) = with_media();
        let d = l_sit(&s);
        let a = s
            .record_goal_attempt(
                attempt(d.summary.goal.id, Some(d.stages[2].id)),
                TODAY,
                60,
                NOW,
            )
            .unwrap()
            .attempt_id;
        let exe = tmp.path().join("foto.jpg");
        fs::write(&exe, b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0rest").unwrap();
        let e = s.import_media(a, &exe, [1; 16], NOW).unwrap_err();
        assert!(e.message.contains("Formato no admitido"));
        let big = jpeg(tmp.path(), "big.jpg", 26 * 1024 * 1024);
        let e = s.import_media(a, &big, [2; 16], NOW).unwrap_err();
        assert!(e.message.contains("25 MB"));
        let media_dir = tmp.path().join("goal-media");
        assert!(!media_dir.exists() || fs::read_dir(&media_dir).unwrap().count() == 0);
        // At most 5 per attempt.
        for k in 0..5u8 {
            let p = jpeg(tmp.path(), &format!("p{k}.jpg"), 100);
            s.import_media(a, &p, [10 + k; 16], NOW).unwrap();
        }
        let p = jpeg(tmp.path(), "p6.jpg", 100);
        assert!(s
            .import_media(a, &p, [20; 16], NOW)
            .unwrap_err()
            .message
            .contains("5"));
    }

    #[test]
    fn large_media_is_served_in_bounded_chunks_and_orphans_are_cleaned() {
        let (s, tmp) = with_media();
        let d = l_sit(&s);
        let a = s
            .record_goal_attempt(
                attempt(d.summary.goal.id, Some(d.stages[2].id)),
                TODAY,
                60,
                NOW,
            )
            .unwrap()
            .attempt_id;
        let src = jpeg(tmp.path(), "big.jpg", 6 * 1024 * 1024);
        let m = s.import_media(a, &src, [0x33; 16], NOW).unwrap();
        // Without a Range header a large file is never loaded whole.
        for range in [None, Some("bytes=0-1,5-9"), Some("items=0-1")] {
            let r = s.serve_media("GET", &own(&s, m.id), range);
            assert_eq!((r.status, r.body.len() as u64), (206, MAX_CHUNK));
            assert!(r.headers.contains(&(
                "Content-Range",
                format!("bytes 0-{}/{}", MAX_CHUNK - 1, 6 * 1024 * 1024)
            )));
        }
        // Startup cleanup removes `.part` leftovers and unregistered stored names only.
        let dir = tmp.path().join("goal-media");
        let part = dir.join(format!("{}.mp4.part", "44".repeat(16)));
        let orphan = dir.join(format!("{}.png", "55".repeat(16)));
        let foreign = dir.join("notes.txt");
        for p in [&part, &orphan, &foreign] {
            fs::write(p, b"x").unwrap();
        }
        s.clean_media_dir();
        assert!(!part.exists() && !orphan.exists());
        assert!(foreign.exists());
        assert!(dir.join(format!("{}.jpg", "33".repeat(16))).is_file());
    }

    #[test]
    fn deleting_an_attempt_removes_its_files_and_keeps_stages() {
        let (s, tmp) = with_media();
        let d = l_sit(&s);
        let r = s
            .record_goal_attempt(
                {
                    let mut a = attempt(d.summary.goal.id, Some(d.stages[2].id));
                    a.duration_s = Some(12.0);
                    a
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap();
        assert!(r.outcome.reaches_stage);
        let mut v = vec![0, 0, 0, 0x18];
        v.extend_from_slice(b"ftypisom");
        v.resize(4096, 0);
        let src = tmp.path().join("intento.mp4");
        fs::write(&src, v).unwrap();
        let m = s.import_media(r.attempt_id, &src, [3; 16], NOW).unwrap();
        assert_eq!(m.mime, "video/mp4");
        let d = s.delete_goal_attempt(r.attempt_id, TODAY, 60, NOW).unwrap();
        assert!(d.attempts.is_empty());
        assert!(d.stages[2].reached_at.is_some());
        assert_eq!(
            fs::read_dir(tmp.path().join("goal-media")).unwrap().count(),
            0
        );
        assert_eq!(d.events.last().unwrap().kind, GoalEventKind::AttemptDeleted);
    }

    #[test]
    fn demanding_skills_carry_the_stop_text() {
        let s = state();
        let mut i = base(GoalKind::Skill, "HSPU");
        i.skill_id = Some("handstand-push-up".into());
        let d = s.create_goal(i, TODAY, 60, NOW).unwrap();
        assert!(d.summary.demanding);
        let stop = d.stop_text.unwrap();
        assert!(stop.contains("Detén el intento") && stop.contains("profesional sanitario"));
    }
}
