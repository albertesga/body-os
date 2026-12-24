//! Recommendation commands. Every rule lives in `body_os_domain::recommend`; this
//! module only reads stored data (reusing the dashboard series, workout history,
//! volume and goal summaries), validates inputs again and stores decisions. Nothing
//! here writes to plan, calendar, sessions, goals or assessments.

use std::collections::{BTreeMap, BTreeSet};

use body_os_domain::assessment::compare::{timing_differs, Point};
use body_os_domain::assessment::result::Conditions;
use body_os_domain::assessment::{Direction, DisplayUnit, Side, ValueKind};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::dashboard::card::step_si;
use body_os_domain::dashboard::{local_date, validate_offset, CardSource};
use body_os_domain::exercise::{Exercise, ExerciseLookup};
use body_os_domain::goals::{GoalKind, GoalStatus};
use body_os_domain::recommend::feedback::{
    is_visible, usefulness_from, Decision, DecisionInput, MAX_DECISIONS,
};
use body_os_domain::recommend::goals::{AttemptIn, GoalIn, StageIn};
use body_os_domain::recommend::sides::{PairInput, SidePairsInput};
use body_os_domain::recommend::stagnation::ExerciseHistory;
use body_os_domain::recommend::trends::{is_power, InputPoint, SeriesInput, SessionRow};
use body_os_domain::recommend::volume::{pick_alternatives, weeks_to_read, GroupWeeks, WeekInput};
use body_os_domain::recommend::{
    evaluate, Alternative, DecisionRecord, EngineInput, ParamSpec, RecommendationSettings,
    RuleCoverage, RuleRecommendation, RuleUsefulness, SeriesSource,
};
use body_os_domain::volume::{weekly_volume, VolumeBasis, DEFAULT_INDIRECT_FACTOR};
use body_os_domain::workout::marks::RecordKind;
use body_os_domain::workout::progress::exercise_progress;
use body_os_domain::ValidationError;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::dashboard::series_key;
use crate::error::AppError;
use body_os_storage::DecisionInsert;

/// Decisions per page of the history.
pub const HISTORY_PAGE: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VolumeTarget {
    pub group_id: String,
    pub weekly_direct_sets: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct VolumeTargetInput {
    pub group_id: String,
    /// None removes the group's target.
    pub weekly_direct_sets: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecommendationsView {
    /// Local date the recommendations were computed for.
    pub computed_on: String,
    pub items: Vec<RuleRecommendation>,
    /// Recommendations that fire but are hidden by a decision.
    pub hidden: u32,
    pub coverage: Vec<RuleCoverage>,
    pub settings: RecommendationSettings,
    pub specs: Vec<ParamSpec>,
    pub volume_targets: Vec<VolumeTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecommendationFeedback {
    pub decisions: Vec<DecisionRecord>,
    pub total: u32,
    pub page: u32,
    pub usefulness: Vec<RuleUsefulness>,
    /// Keys whose latest decision is a dismissal (they can be restored).
    pub restorable: Vec<String>,
}

fn local(utc: &str, offset: i32) -> Option<String> {
    local_date(utc, offset).map(|d| d.to_string())
}

/// UTC instant a little before the local day `d` starts, whatever the offset.
fn utc_floor(d: CivilDate) -> String {
    format!("{}T00:00:00Z", d.add_days(-1))
}

impl AppState {
    fn compute_recommendations(
        &self,
        today: CivilDate,
        offset: i32,
        today_s: &str,
        now: &str,
    ) -> Result<(Vec<RuleRecommendation>, Vec<RuleCoverage>), AppError> {
        let db = self.db()?;
        let settings = db.recommendation_settings()?;
        // Training: per-exercise sessions (stagnation) and e1RM series (recovery).
        let mut exercises = Vec::new();
        let mut training = Vec::new();
        for id in db.trained_exercise_ids()? {
            let (external, inc) = self.external_and_increment(&id)?;
            let name = self
                .with_library(|lib| Ok(lib.exercise(&id).map(|e| e.name.es.clone())))?
                .unwrap_or_else(|| id.clone());
            let data = db.exercise_sessions(&id, None, None)?;
            if external {
                let progress = exercise_progress(&id, &data, true, RecordKind::Load, inc);
                let points: Vec<InputPoint> = progress
                    .points
                    .iter()
                    .filter_map(|p| {
                        Some(InputPoint {
                            on: local(&p.started_at, offset)?,
                            at: p.started_at.clone(),
                            value: p.e1rm_kg?,
                            estimated: p.e1rm_without_rir,
                            conditions: None,
                        })
                    })
                    .collect();
                if !points.is_empty() {
                    training.push(SeriesInput {
                        key: series_key(CardSource::Training, &id, Side::None),
                        source: SeriesSource::Training,
                        ref_id: id.clone(),
                        name: name.clone(),
                        side: Side::None,
                        unit: DisplayUnit::Kg,
                        direction: Direction::HigherBetter,
                        step_si: step_si(DisplayUnit::Kg, Some(inc)),
                        power: false,
                        threshold: None,
                        threshold_source: None,
                        points,
                    });
                }
            }
            let sessions = data
                .into_iter()
                .filter_map(|d| Some((local(&d.started_at, offset)?, d)))
                .collect();
            exercises.push(ExerciseHistory {
                exercise_id: id,
                name,
                external,
                increment_kg: inc,
                sessions,
            });
        }

        // Assessment series, as the dashboard builds them, with each result's conditions.
        let mut points: BTreeMap<String, Vec<Point>> = BTreeMap::new();
        for (metric, p) in db.comparison_points(None)? {
            points.entry(metric).or_default().push(p);
        }
        let mut conditions: BTreeMap<String, Conditions> = BTreeMap::new();
        for metric in points.keys() {
            for m in db.list_measurements(metric)? {
                conditions.insert(m.id.to_string(), m.conditions);
            }
        }
        let mut series: Vec<SeriesInput> = Vec::new();
        let mut side_pairs: Vec<SidePairsInput> = Vec::new();
        let mut seen_side_metric: BTreeSet<String> = BTreeSet::new();
        for a in self.all_assessment_series(&points)? {
            let step = step_si(a.spec.display_unit, a.increment_kg);
            if a.spec.per_side && seen_side_metric.insert(a.spec.id.clone()) {
                side_pairs.push(SidePairsInput {
                    metric_id: a.spec.id.clone(),
                    name: a.spec.name.clone(),
                    unit: a.spec.display_unit,
                    direction: a.spec.direction,
                    step_si: step,
                    threshold: a.threshold.clone(),
                    threshold_source: a.threshold_source.clone(),
                    pairs: pairs_of(points.get(&a.spec.id).map_or(&[][..], |v| v)),
                });
            }
            if a.points.is_empty() {
                continue;
            }
            series.push(SeriesInput {
                key: series_key(CardSource::Assessment, &a.spec.id, a.side),
                source: SeriesSource::Assessment,
                ref_id: a.spec.id.clone(),
                name: a.spec.name.clone(),
                side: a.side,
                unit: a.spec.display_unit,
                direction: a.spec.direction,
                step_si: step,
                power: is_power(a.spec.category),
                threshold: a.threshold.clone(),
                threshold_source: a.threshold_source.clone(),
                points: a
                    .points
                    .iter()
                    .map(|p| InputPoint {
                        on: p.performed_on.clone(),
                        at: p.performed_at.clone(),
                        value: p.value,
                        estimated: p.value_kind == ValueKind::Estimated,
                        conditions: conditions.get(&p.group_id).cloned(),
                    })
                    .collect(),
            });
        }
        series.extend(training);

        // Sessions of the recent weeks for the recovery context.
        let sessions: Vec<SessionRow> = db
            .session_summaries(&utc_floor(today.add_days(-31)))?
            .into_iter()
            .filter_map(|r| {
                Some(SessionRow {
                    session_id: r.session_id,
                    on: local(&r.started_at, offset)?,
                    cancelled: r.cancelled,
                    working_sets: r.working_sets,
                    rir_sum: r.rir_sum,
                    rir_n: r.rir_n,
                    rir_target_sum: r.rir_target_sum,
                    rir_target_n: r.rir_target_n,
                    rest_sum: r.rest_sum,
                    rest_n: r.rest_n,
                    pain: r.pain,
                })
            })
            .collect();

        let groups = self.group_weeks(today, offset, &settings)?;
        let goals = self.goal_inputs(offset, today_s, now)?;

        // Alternatives for the volume rule.
        let custom = self.custom_exercises()?;
        // Exercises of the active plan or done in the weeks the volume rule reads are
        // not "alternatives": adding sets to them is a separate option.
        let mut in_plan: BTreeSet<String> = db
            .list_routines(false)?
            .iter()
            .flat_map(|r| r.current.items.iter().map(|i| i.exercise_id.clone()))
            .collect();
        let read_from = today
            .week_start()
            .add_days(-7 * i64::from(weeks_to_read(&settings)));
        in_plan.extend(
            db.completed_working_sets(Some(&utc_floor(read_from)))?
                .into_iter()
                .map(|s| s.exercise_id),
        );
        let mut preferred: BTreeSet<String> = db
            .get_active_exercise_selection()?
            .into_iter()
            .map(|s| s.exercise_id)
            .collect();
        preferred.extend(db.list_favorites()?);
        let equipment = db.get_profile()?.map(|p| p.equipment).unwrap_or_default();
        let all: Vec<&Exercise> = self
            .catalog_ex()
            .exercises
            .iter()
            .chain(custom.iter())
            .collect();
        let alternatives = |group: &str| -> Vec<Alternative> {
            pick_alternatives(
                group,
                self.catalog,
                all.iter().copied(),
                &in_plan,
                &preferred,
                &equipment,
            )
        };

        Ok(evaluate(&EngineInput {
            today,
            settings,
            exercises,
            groups,
            series,
            sessions,
            side_pairs,
            goals,
            alternatives: &alternatives,
        }))
    }

    /// Done and planned direct sets per muscle group for the complete weeks the
    /// volume rule reads (the current week is not complete and is left out).
    fn group_weeks(
        &self,
        today: CivilDate,
        offset: i32,
        st: &RecommendationSettings,
    ) -> Result<Vec<GroupWeeks>, AppError> {
        let db = self.db()?;
        let this_week = today.week_start();
        let n = i64::from(weeks_to_read(st));
        let weeks: Vec<CivilDate> = (1..=n).rev().map(|i| this_week.add_days(-7 * i)).collect();
        let first = weeks.first().copied().unwrap_or(this_week);
        let mut done_sets: BTreeMap<String, Vec<(String, u32)>> = BTreeMap::new();
        for s in db.completed_working_sets(Some(&utc_floor(first)))? {
            let Some(d) = local_date(&s.started_at, offset) else {
                continue;
            };
            let w = d.week_start();
            if w >= first && w < this_week {
                done_sets
                    .entry(w.to_string())
                    .or_default()
                    .push((s.exercise_id, s.sets));
            }
        }
        let targets = db.volume_targets()?;
        let mut by_group: BTreeMap<String, Vec<WeekInput>> = BTreeMap::new();
        for w in &weeks {
            let key = w.to_string();
            let sets = done_sets.get(&key).cloned().unwrap_or_default();
            let done = self.with_library(|lib| {
                Ok(weekly_volume(
                    &key,
                    VolumeBasis::Scheduled,
                    &sets,
                    lib,
                    self.catalog,
                    DEFAULT_INDIRECT_FACTOR,
                    false,
                ))
            })?;
            let planned =
                Some(self.get_weekly_volume(&key)?).filter(|v| v.basis == VolumeBasis::Scheduled);
            for g in &done.groups {
                let p = planned
                    .as_ref()
                    .and_then(|v| v.groups.iter().find(|x| x.group_id == g.group_id))
                    .map(|x| x.count.direct);
                by_group
                    .entry(g.group_id.clone())
                    .or_default()
                    .push(WeekInput {
                        week_start: key.clone(),
                        done_direct: g.count.direct,
                        done_indirect: g.count.indirect,
                        planned_direct: p,
                    });
            }
        }
        Ok(self
            .catalog
            .groups
            .iter()
            .map(|g| GroupWeeks {
                group_id: g.id.clone(),
                name: g.name.es.clone(),
                target: targets.get(&g.id).copied(),
                weeks: by_group.remove(&g.id).unwrap_or_default(),
            })
            .collect())
    }

    fn goal_inputs(&self, offset: i32, today: &str, now: &str) -> Result<Vec<GoalIn>, AppError> {
        let db = self.db()?;
        let goals: Vec<_> = db
            .list_goals()?
            .into_iter()
            .filter(|g| g.status == GoalStatus::Active)
            .collect();
        if goals.is_empty() {
            return Ok(vec![]);
        }
        let shared = self.shared(today, offset, now)?;
        let mut out = Vec::new();
        for g in goals {
            // The rule asks for attempts and suggests a step in between: neither fits a
            // body measurement.
            if self.is_measurement(&g)? {
                continue;
            }
            let stages = db.goal_stages(g.id)?;
            let attempts = db.goal_attempts(g.id)?;
            let position: BTreeMap<u32, u32> = stages.iter().map(|s| (s.id, s.position)).collect();
            let (summary, milestones, series) = self.summarize(g.clone(), &shared)?;
            let skill = g.kind == GoalKind::Skill;
            out.push(GoalIn {
                goal_id: g.id,
                title: g.title.clone(),
                kind: g.kind,
                active: true,
                created_on: local(&g.created_at, offset).unwrap_or_default(),
                stages: stages
                    .iter()
                    .map(|s| StageIn {
                        position: s.position,
                        name: s.name.clone(),
                        criterion: s.criterion,
                        reached_on: s.reached_at.as_deref().and_then(|r| local(r, offset)),
                    })
                    .collect(),
                milestones: milestones
                    .iter()
                    .map(|m| {
                        (
                            m.milestone.value_si,
                            m.reached_at.as_deref().and_then(|r| local(r, offset)),
                        )
                    })
                    .collect(),
                attempts: attempts
                    .iter()
                    .map(|a| AttemptIn {
                        on: a.performed_on.clone(),
                        stage_position: a.stage_id.and_then(|id| position.get(&id).copied()),
                        duration_s: a.duration_s,
                        value: a.value_si,
                    })
                    .collect(),
                series: series.iter().map(|p| (p.on.clone(), p.value)).collect(),
                unit: summary.display_unit,
                step_si: summary.display_step_si,
                direction: summary.direction.unwrap_or(Direction::HigherBetter),
                start_si: if skill { None } else { summary.start_si },
                current_si: if skill { None } else { summary.current_si },
                target_si: if skill { None } else { summary.target_si },
            });
        }
        Ok(out)
    }

    fn recommendations_view(
        &self,
        today: CivilDate,
        offset: i32,
        today_s: &str,
        now: &str,
    ) -> Result<RecommendationsView, AppError> {
        let (all, coverage) = self.compute_recommendations(today, offset, today_s, now)?;
        let db = self.db()?;
        let settings = db.recommendation_settings()?;
        let latest = db.latest_recommendation_decisions()?;
        let total = all.len() as u32;
        let items: Vec<RuleRecommendation> = all
            .into_iter()
            .filter(|r| {
                let last = latest
                    .get(&r.key)
                    .and_then(|d| Some((d, local_date(&d.decided_at, offset)?)));
                is_visible(r, last, today, settings.ignore_days)
            })
            .collect();
        Ok(RecommendationsView {
            computed_on: today.to_string(),
            hidden: total - items.len() as u32,
            items,
            coverage,
            settings,
            specs: RecommendationSettings::specs(),
            volume_targets: db
                .volume_targets()?
                .into_iter()
                .map(|(group_id, weekly_direct_sets)| VolumeTarget {
                    group_id,
                    weekly_direct_sets,
                })
                .collect(),
        })
    }

    pub fn get_recommendations(
        &self,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<RecommendationsView, AppError> {
        let offset = validate_offset(utc_offset_min)?;
        let day = CivilDate::parse_local_today(today, now)?;
        self.recommendations_view(day, offset, today, now)
    }

    pub fn decide_recommendation(
        &self,
        input: DecisionInput,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<RecommendationsView, AppError> {
        let input = input.validate()?;
        let offset = validate_offset(utc_offset_min)?;
        let day = CivilDate::parse_local_today(today, now)?;
        let db = self.db()?;
        let latest = db.latest_recommendation_decisions()?;
        let (all, _) = self.compute_recommendations(day, offset, today, now)?;
        let current = all.into_iter().find(|r| r.key == input.key);
        let snapshot = if input.decision == Decision::Restored {
            let last = latest
                .get(&input.key)
                .filter(|d| d.decision == Decision::Dismissed)
                .ok_or_else(|| {
                    ValidationError::new(
                        "decision",
                        "Solo se restauran recomendaciones descartadas.",
                    )
                })?;
            current.unwrap_or_else(|| last.snapshot.clone())
        } else {
            match current {
                Some(r) if r.evidence_key == input.evidence_key => r,
                _ => return Err(AppError::stale(
                    "La recomendación ha cambiado con datos nuevos. Se ha actualizado la lista.",
                )),
            }
        };
        match db.insert_recommendation_decision(
            &snapshot,
            input.decision,
            input.reason,
            input.fatigue,
            now,
        )? {
            DecisionInsert::Inserted(_) => {}
            DecisionInsert::Full => {
                return Err(ValidationError::new(
                    "decision",
                    "Se ha alcanzado el máximo de decisiones guardadas.",
                )
                .into())
            }
            DecisionInsert::TooLarge => {
                return Err(ValidationError::new(
                    "decision",
                    "Esta recomendación es demasiado grande para guardarla.",
                )
                .into())
            }
        }
        self.recommendations_view(day, offset, today, now)
    }

    pub fn get_recommendation_feedback(
        &self,
        page: u32,
    ) -> Result<RecommendationFeedback, AppError> {
        if page > MAX_DECISIONS / HISTORY_PAGE {
            return Err(ValidationError::new("page", "Página no válida.").into());
        }
        let db = self.db()?;
        let restorable = db
            .latest_recommendation_decisions()?
            .into_values()
            .filter(|d| d.decision == Decision::Dismissed)
            .map(|d| d.key)
            .collect();
        Ok(RecommendationFeedback {
            decisions: db.recommendation_decisions(HISTORY_PAGE, page * HISTORY_PAGE)?,
            total: db.count_recommendation_decisions()?,
            page,
            usefulness: usefulness_from(&db.recommendation_decision_counts()?),
            restorable,
        })
    }

    pub fn save_recommendation_settings(
        &self,
        settings: RecommendationSettings,
    ) -> Result<RecommendationSettings, AppError> {
        let s = settings.validate()?;
        self.db()?.save_recommendation_settings(&s)?;
        Ok(s)
    }

    pub fn save_volume_targets(
        &self,
        targets: Vec<VolumeTargetInput>,
        now: &str,
    ) -> Result<Vec<VolumeTarget>, AppError> {
        let known: BTreeSet<&str> = self.catalog.groups.iter().map(|g| g.id.as_str()).collect();
        let mut seen = BTreeSet::new();
        let mut keep: Vec<(String, u32)> = Vec::new();
        for t in &targets {
            if !known.contains(t.group_id.as_str()) {
                return Err(ValidationError::new("group_id", "Grupo muscular desconocido.").into());
            }
            if !seen.insert(t.group_id.as_str()) {
                return Err(ValidationError::new("group_id", "Grupo muscular repetido.").into());
            }
            if let Some(n) = t.weekly_direct_sets {
                if !(1..=40).contains(&n) {
                    return Err(ValidationError::new(
                        "weekly_direct_sets",
                        "El objetivo semanal va de 1 a 40 series directas.",
                    )
                    .into());
                }
                keep.push((t.group_id.clone(), n));
            }
        }
        let db = self.db()?;
        db.replace_volume_targets(&keep, now)?;
        Ok(keep
            .into_iter()
            .map(|(group_id, weekly_direct_sets)| VolumeTarget {
                group_id,
                weekly_direct_sets,
            })
            .collect())
    }
}

/// (right, left) of one measurement.
type SidesOf<'a> = (Option<&'a Point>, Option<&'a Point>);

/// Results with both sides in the same measurement, from the latest source and
/// timing method only (never mixed), oldest first.
fn pairs_of(points: &[Point]) -> Vec<PairInput> {
    let Some(latest) = points
        .iter()
        .max_by(|a, b| a.performed_at.cmp(&b.performed_at))
    else {
        return vec![];
    };
    let mut by_group: BTreeMap<(String, String), SidesOf> = BTreeMap::new();
    for p in points
        .iter()
        .filter(|p| p.source == latest.source && !timing_differs(latest, p))
    {
        let e = by_group
            .entry((p.performed_at.clone(), p.group_id.clone()))
            .or_default();
        match p.side {
            Side::Right => e.0 = Some(p),
            Side::Left => e.1 = Some(p),
            Side::None => {}
        }
    }
    by_group
        .into_values()
        .filter_map(|(r, l)| {
            let (r, l) = (r?, l?);
            Some(PairInput {
                on: r.performed_on.clone(),
                at: r.performed_at.clone(),
                right: r.value,
                left: l.value,
                estimated: r.value_kind == ValueKind::Estimated
                    || l.value_kind == ValueKind::Estimated,
            })
        })
        .collect()
}

#[tauri::command]
pub fn get_recommendations(
    state: State<'_, AppState>,
    today: String,
    utc_offset_min: i32,
) -> Result<RecommendationsView, AppError> {
    state.get_recommendations(&today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn decide_recommendation(
    state: State<'_, AppState>,
    input: DecisionInput,
    today: String,
    utc_offset_min: i32,
) -> Result<RecommendationsView, AppError> {
    state.decide_recommendation(input, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn get_recommendation_feedback(
    state: State<'_, AppState>,
    page: u32,
) -> Result<RecommendationFeedback, AppError> {
    state.get_recommendation_feedback(page)
}

#[tauri::command]
pub fn save_recommendation_settings(
    state: State<'_, AppState>,
    settings: RecommendationSettings,
) -> Result<RecommendationSettings, AppError> {
    state.save_recommendation_settings(settings)
}

#[tauri::command]
pub fn save_volume_targets(
    state: State<'_, AppState>,
    targets: Vec<VolumeTargetInput>,
) -> Result<Vec<VolumeTarget>, AppError> {
    state.save_volume_targets(targets, &now_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::tests::train;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::assessment::result::{AttemptInput, ResultInput, SideInput};
    use body_os_domain::assessment::MeasurementSource;
    use body_os_domain::dashboard::TargetKind;
    use body_os_domain::goals::{GoalCategory, GoalInput, GoalPriority, TargetRef};
    use body_os_domain::profile::GoalId;
    use body_os_domain::recommend::engine::CoverageStatus;
    use body_os_domain::recommend::feedback::DismissReason;
    use body_os_domain::recommend::{Evidence, RuleId};

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn state() -> AppState {
        state_with_profile(GoalId::Hypertrophy, 3600)
    }

    fn record(s: &AppState, metric: &str, on: &str, sides: &[(Side, f64)]) {
        s.submit_readiness_check(on.into(), vec![], &format!("{on}T08:00:00Z"))
            .ok();
        s.record_assessment_result(
            ResultInput {
                metric_id: metric.into(),
                performed_at: format!("{on}T09:00:00Z"),
                performed_on: on.into(),
                measurement_source: MeasurementSource::Field,
                sides: sides
                    .iter()
                    .map(|(side, v)| SideInput {
                        side: *side,
                        attempts: vec![AttemptInput {
                            value: Some(*v),
                            valid: true,
                            ..Default::default()
                        }],
                    })
                    .collect(),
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

    fn view(s: &AppState) -> RecommendationsView {
        s.get_recommendations(TODAY, 60, NOW).unwrap()
    }

    fn find<'a>(v: &'a RecommendationsView, key: &str) -> Option<&'a RuleRecommendation> {
        v.items.iter().find(|r| r.key == key)
    }

    fn decide(
        s: &AppState,
        r: &RuleRecommendation,
        d: Decision,
        reason: Option<DismissReason>,
    ) -> Result<RecommendationsView, AppError> {
        s.decide_recommendation(
            DecisionInput {
                key: r.key.clone(),
                evidence_key: r.evidence_key.clone(),
                decision: d,
                reason,
                fatigue: None,
            },
            TODAY,
            60,
            NOW,
        )
    }

    /// Every table except the recommendation ones, as text, to prove nothing else changes.
    fn dump_other_tables(s: &AppState) -> String {
        s.db()
            .unwrap()
            .dump_tables_except(&[
                "recommendation_decision",
                "recommendation_settings",
                "volume_target",
            ])
            .unwrap()
    }

    #[test]
    fn new_user_has_no_recommendations_and_says_what_is_missing() {
        let s = state();
        let v = view(&s);
        assert!(v.items.is_empty());
        assert_eq!(v.hidden, 0);
        assert_eq!(v.coverage.len(), 6);
        assert!(v
            .coverage
            .iter()
            .all(|c| c.status == CoverageStatus::MissingData));
        assert_eq!(v.settings, RecommendationSettings::default());
        assert_eq!(v.specs.len(), 11);
    }

    #[test]
    fn stagnation_and_volume_from_real_sessions_with_decisions() {
        let s = state();
        for (on, load) in [
            ("2026-11-12", 70.0),
            ("2026-11-23", 70.0),
            ("2026-11-30", 70.0),
            ("2026-12-07", 67.5),
        ] {
            train(&s, on, "barbell-bench-press", load, 3);
        }
        s.save_volume_targets(
            vec![VolumeTargetInput {
                group_id: "chest".into(),
                weekly_direct_sets: Some(10),
            }],
            NOW,
        )
        .unwrap();
        let before = dump_other_tables(&s);
        let v = view(&s);
        let stag = find(&v, "exercise-stagnation:barbell-bench-press")
            .expect("stagnation")
            .clone();
        let vol = find(&v, "volume-deficit:chest").expect("volume").clone();
        let Evidence::VolumeDeficit(e) = &vol.evidence else {
            panic!()
        };
        let deficits: Vec<u32> = e.weeks.iter().map(|w| w.deficit).collect();
        // Four complete weeks are read: 3, 0, 3 and 3 sets of a target of 10.
        assert_eq!(deficits, vec![7, 10, 7, 7]);
        assert_eq!(
            vol.confidence.level,
            body_os_domain::recommend::ConfidenceLevel::High
        );
        assert!(e.alternatives.len() <= 3 && !e.alternatives.is_empty());
        assert!(e
            .alternatives
            .iter()
            .all(|a| a.exercise_id != "barbell-bench-press"));

        // Stale evidence is refused and nothing is stored.
        let mut stale = stag.clone();
        stale.evidence_key = "old".into();
        let err = decide(&s, &stale, Decision::Ignored, None).unwrap_err();
        assert_eq!(err.kind, crate::error::AppErrorKind::Stale);

        // Accept hides it; the program does not change.
        let v = decide(&s, &vol, Decision::Accepted, None).unwrap();
        assert!(find(&v, &vol.key).is_none());
        assert_eq!(v.hidden, 1);

        // Dismiss with a reason, then restore from the history.
        let v = decide(
            &s,
            &stag,
            Decision::Dismissed,
            Some(DismissReason::AlreadyKnown),
        )
        .unwrap();
        assert!(find(&v, &stag.key).is_none());
        let fb = s.get_recommendation_feedback(0).unwrap();
        assert_eq!(fb.total, 2);
        assert_eq!(fb.restorable, vec![stag.key.clone()]);
        assert_eq!(fb.decisions[0].reason, Some(DismissReason::AlreadyKnown));
        let u = fb
            .usefulness
            .iter()
            .find(|u| u.rule_id == RuleId::VolumeDeficit)
            .unwrap();
        assert_eq!(u.accepted, 1);
        assert_eq!(u.acceptance_pct, None);
        let v = decide(&s, &stag, Decision::Restored, None).unwrap();
        assert!(find(&v, &stag.key).is_some());

        // Restoring something not dismissed is refused.
        assert!(decide(&s, &vol, Decision::Restored, None).is_err());

        // Fatigue only goes with recovery recommendations.
        let err = s
            .decide_recommendation(
                DecisionInput {
                    key: stag.key.clone(),
                    evidence_key: stag.evidence_key.clone(),
                    decision: Decision::Accepted,
                    reason: None,
                    fatigue: Some(3),
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("fatigue"));

        assert_eq!(
            before,
            dump_other_tables(&s),
            "recommendations never change the program"
        );
    }

    #[test]
    fn ignored_comes_back_with_a_new_session() {
        let s = state();
        for (on, load) in [
            ("2026-11-12", 70.0),
            ("2026-11-23", 70.0),
            ("2026-11-30", 70.0),
            ("2026-12-03", 67.5),
        ] {
            train(&s, on, "barbell-bench-press", load, 3);
        }
        let v = view(&s);
        let stag = find(&v, "exercise-stagnation:barbell-bench-press")
            .unwrap()
            .clone();
        let v = decide(&s, &stag, Decision::Ignored, None).unwrap();
        assert!(find(&v, &stag.key).is_none());
        train(&s, "2026-12-08", "barbell-bench-press", 67.5, 3);
        assert!(find(&view(&s), &stag.key).is_some());
    }

    #[test]
    fn assessments_trigger_recovery_sides_and_power() {
        let s = state();
        for (on, r, l) in [
            ("2026-11-15", 50.0, 44.0),
            ("2026-11-25", 48.0, 42.0),
            ("2026-12-05", 46.0, 40.0),
        ] {
            record(
                &s,
                "grip-strength",
                on,
                &[(Side::Right, r), (Side::Left, l)],
            );
        }
        for (on, v) in [
            ("2026-10-21", 40.0),
            ("2026-11-20", 38.0),
            ("2026-12-09", 36.0),
        ] {
            record(&s, "countermovement-jump", on, &[(Side::None, v)]);
        }
        // Both grip sides are one metric: not enough for the rule (minimum 2).
        assert!(find(&view(&s), "recovery-decline:recovery").is_none());
        for (on, load) in [
            ("2026-11-20", 100.0),
            ("2026-11-27", 95.0),
            ("2026-12-04", 90.0),
        ] {
            train(&s, on, "barbell-back-squat", load, 3);
        }
        let v = view(&s);
        let rec = find(&v, "recovery-decline:recovery").expect("recovery");
        assert_eq!(
            rec.question,
            Some(body_os_domain::recommend::QuestionKind::Fatigue)
        );
        let Evidence::RecoveryDecline(e) = &rec.evidence else {
            panic!()
        };
        assert_eq!(e.series.len(), 3);
        assert_eq!(rec.confidence.data_used, 2);
        let sides = find(&v, "side-difference:grip-strength").expect("sides");
        let Evidence::SideDifference(e) = &sides.evidence else {
            panic!()
        };
        assert_eq!(e.pairs.len(), 3);
        assert_eq!(e.pairs[2].diff_pct, 13);
        assert!(v
            .items
            .iter()
            .any(|r| r.key == "power-decline:assessment:countermovement-jump:none"));

        // Fatigue answer is stored with the recovery decision.
        let rec = rec.clone();
        s.decide_recommendation(
            DecisionInput {
                key: rec.key.clone(),
                evidence_key: rec.evidence_key.clone(),
                decision: Decision::Accepted,
                reason: None,
                fatigue: Some(4),
            },
            TODAY,
            60,
            NOW,
        )
        .unwrap();
        let fb = s.get_recommendation_feedback(0).unwrap();
        assert_eq!(fb.decisions[0].fatigue, Some(4));
    }

    #[test]
    fn stalled_skill_goal_proposes_the_next_stage() {
        let s = state();
        let input = GoalInput {
            kind: GoalKind::Skill,
            title: "L-sit".into(),
            category: GoalCategory::Other,
            priority: GoalPriority::Medium,
            due_date: None,
            skill_id: Some("l-sit".into()),
            stages: vec![],
            initial_reached: 2,
            target_ref: None,
            target_value_si: None,
            free: None,
            milestones: vec![],
        };
        s.create_goal(input, "2026-10-01", 60, "2026-10-01T10:00:00Z")
            .unwrap();
        let v = view(&s);
        let g = v
            .items
            .iter()
            .find(|r| r.rule.id == RuleId::GoalStalled)
            .expect("goal");
        let Evidence::GoalStalled(e) = &g.evidence else {
            panic!()
        };
        assert_eq!(e.entries_in_window, 0);
        assert!(e.next_step.is_some());
    }

    #[test]
    fn a_waist_goal_is_never_asked_for_attempts() {
        let s = state();
        record(
            &s,
            "waist-circumference",
            "2026-09-30",
            &[(Side::None, 90.0)],
        );
        let input = GoalInput {
            kind: GoalKind::Performance,
            title: "Cintura".into(),
            category: GoalCategory::Other,
            priority: GoalPriority::Medium,
            due_date: None,
            skill_id: None,
            stages: vec![],
            initial_reached: 0,
            target_ref: Some(TargetRef {
                kind: TargetKind::Assessment,
                ref_id: "waist-circumference".into(),
                side: Side::None,
            }),
            target_value_si: Some(0.80),
            free: None,
            milestones: vec![],
        };
        s.create_goal(input, "2026-10-01", 60, "2026-10-01T10:00:00Z")
            .unwrap();
        assert!(view(&s)
            .items
            .iter()
            .all(|r| r.rule.id != RuleId::GoalStalled));
    }

    #[test]
    fn settings_and_targets_are_validated() {
        let s = state();
        let bad = RecommendationSettings {
            stagnation_weeks: 1,
            ..Default::default()
        };
        assert_eq!(
            s.save_recommendation_settings(bad)
                .unwrap_err()
                .field
                .as_deref(),
            Some("stagnation_weeks")
        );
        assert_eq!(view(&s).settings.stagnation_weeks, 3);
        let ok = RecommendationSettings {
            asymmetry_pct: 20,
            ..Default::default()
        };
        s.save_recommendation_settings(ok).unwrap();
        assert_eq!(view(&s).settings.asymmetry_pct, 20);
        let err = s
            .save_volume_targets(
                vec![VolumeTargetInput {
                    group_id: "tail".into(),
                    weekly_direct_sets: Some(10),
                }],
                NOW,
            )
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("group_id"));
        let err = s
            .save_volume_targets(
                vec![VolumeTargetInput {
                    group_id: "back".into(),
                    weekly_direct_sets: Some(41),
                }],
                NOW,
            )
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("weekly_direct_sets"));
        let t = s
            .save_volume_targets(
                vec![
                    VolumeTargetInput {
                        group_id: "back".into(),
                        weekly_direct_sets: Some(10),
                    },
                    VolumeTargetInput {
                        group_id: "chest".into(),
                        weekly_direct_sets: None,
                    },
                ],
                NOW,
            )
            .unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(view(&s).volume_targets[0].group_id, "back");
        assert!(s.get_recommendation_feedback(10_000).is_err());
    }
}
