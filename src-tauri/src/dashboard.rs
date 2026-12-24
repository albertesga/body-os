//! Performance dashboard commands. Read-only over training, assessment and selection
//! data, plus the per-metric targets. Every rule lives in `body_os_domain::dashboard`;
//! this module only gathers stored data and validates inputs again.

use std::collections::{BTreeMap, BTreeSet};

use body_os_domain::assessment::compare::{threshold, timing_differs, Point, Threshold};
use body_os_domain::assessment::{
    AssessmentCatalog, Direction, DisplayUnit, EvidenceClass, MetricSpec, Side, ValueKind,
};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::dashboard::card::{
    build_card, round_to, short_citation, step_si, CardInput, MetricCard, SeriesPoint,
};
use body_os_domain::dashboard::dimensions::{DimensionId, DimensionMap, CUSTOM_SUBDIMENSION};
use body_os_domain::dashboard::muscle::{
    done_volume, primary_muscles, region_statuses, ReferenceSeries, RegionStatus, WeekSets,
};
use body_os_domain::dashboard::targets::{self, E1RM_TARGET_RANGE};
use body_os_domain::dashboard::{
    local_date, summarize, validate_offset, CardSource, DashboardMeta, MetricTarget, PeriodKind,
    PeriodRange, Summary, TargetInput, TargetKind, TargetStatus,
};
use body_os_domain::exercise::{ActiveSelection, ExerciseLookup, Participation};
use body_os_domain::volume::VolumeBasis;
use body_os_domain::workout::progress::ExerciseProgress;
use body_os_domain::ValidationError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;

/// (exercise id, name, load increment, e1RM sessions).
pub(crate) type TrainingSeries = (String, String, f64, Vec<SeriesPoint>);

/// Weeks of done/planned volume shown in the muscle panel.
const MUSCLE_WEEKS: i64 = 8;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SubdimensionView {
    pub id: String,
    pub name: String,
    /// False: no catalog metric yet ("sin métrica en el catálogo").
    pub in_catalog: bool,
    pub cards: Vec<MetricCard>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DimensionView {
    pub id: DimensionId,
    pub name: String,
    pub name_en: String,
    pub subdimensions: Vec<SubdimensionView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DashboardView {
    pub period: PeriodRange,
    pub previous_period: Option<PeriodRange>,
    pub dimensions: Vec<DimensionView>,
    pub summary: Summary,
    pub regions: Vec<RegionStatus>,
    pub meta: DashboardMeta,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LinkedAssessment {
    pub metric_id: String,
    pub name: String,
    pub side: Side,
    pub display_unit: DisplayUnit,
    pub evidence_class: EvidenceClass,
    pub latest: Option<SeriesPoint>,
    /// Display step in SI (load increment for e1RM tests).
    pub display_step_si: f64,
}

/// A target of the muscle with what is needed to show it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MuscleTarget {
    pub name: String,
    pub display_unit: DisplayUnit,
    pub display_step_si: f64,
    pub status: TargetStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MusclePerformance {
    pub muscle_id: String,
    pub period: PeriodRange,
    pub exercises: Vec<ActiveSelection>,
    pub weeks: Vec<WeekSets>,
    pub reference_exercise_id: Option<String>,
    /// e1RM progress of the reference exercise, points of the period only.
    pub reference: Option<ExerciseProgress>,
    pub assessments: Vec<LinkedAssessment>,
    pub targets: Vec<MuscleTarget>,
}

pub(crate) fn series_key(source: CardSource, ref_id: &str, side: Side) -> String {
    match source {
        CardSource::Assessment => format!("assessment:{ref_id}:{}", side.as_id()),
        CardSource::Training => format!("training:{ref_id}"),
    }
}

fn to_series(p: &Point) -> SeriesPoint {
    SeriesPoint {
        on: p.performed_on.clone(),
        at: p.performed_at.clone(),
        value: p.value,
        estimated: p.value_kind == ValueKind::Estimated,
    }
}

fn check_id(id: &str, field: &str) -> Result<(), ValidationError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(ValidationError::new(field, "Identificador no válido."));
    }
    Ok(())
}

/// Splits an assessment metric's points into one series per side, keeping the
/// measurement source and timing method of the latest point (never mixed). Returns
/// (side, points, other sources excluded).
pub(crate) fn assessment_series(points: &[Point]) -> Vec<(Side, Vec<Point>, bool)> {
    let mut by_side: BTreeMap<Side, Vec<&Point>> = BTreeMap::new();
    for p in points {
        by_side.entry(p.side).or_default().push(p);
    }
    by_side
        .into_iter()
        .map(|(side, pts)| {
            let latest = pts
                .iter()
                .max_by(|a, b| a.performed_at.cmp(&b.performed_at));
            let source = latest.map(|p| p.source);
            // Same source and, when both carry one, the same timing or measuring
            // method (as assessment comparison does): never mix them in one series.
            let kept: Vec<Point> = pts
                .iter()
                .filter(|p| Some(p.source) == source)
                .filter(|p| latest.is_none_or(|l| !timing_differs(l, p)))
                .map(|p| (*p).clone())
                .collect();
            let excluded = kept.len() < pts.len();
            (side, kept, excluded)
        })
        .collect()
}

/// One assessment series as the dashboard shows it (shared with reports).
pub(crate) struct AssessmentSeries {
    pub spec: MetricSpec,
    pub dimension: DimensionId,
    pub subdimension: String,
    pub threshold: Option<Threshold>,
    pub threshold_source: Option<String>,
    pub increment_kg: Option<f64>,
    pub side: Side,
    pub points: Vec<Point>,
    pub other_sources_excluded: bool,
}

/// Record an estimated 1RM comes from.
#[derive(Clone, Copy)]
pub(crate) enum E1rmSource {
    Workout(u32),
    Mark(u32),
}

/// Estimated 1RM over time of one external-load exercise (shared with reports).
pub(crate) struct TrainingE1rm {
    pub exercise_id: String,
    pub name: String,
    pub increment_kg: f64,
    /// Oldest first, each with the record it comes from.
    pub points: Vec<(SeriesPoint, E1rmSource)>,
}

impl AppState {
    fn today(&self, today: &str, now: &str) -> Result<CivilDate, AppError> {
        Ok(CivilDate::parse_local_today(today, now)?)
    }

    /// Catalog metrics (deprecated ones only with results) and the user's metrics.
    fn dashboard_specs(
        &self,
        with_results: &BTreeSet<String>,
    ) -> Result<Vec<MetricSpec>, AppError> {
        let catalog = AssessmentCatalog::bundled();
        let mut specs: Vec<MetricSpec> = catalog
            .metrics
            .iter()
            .filter(|m| !m.deprecated || with_results.contains(&m.id))
            .map(|m| m.spec(catalog.version))
            .collect();
        specs.extend(
            self.db()?
                .list_custom_metrics()?
                .iter()
                .filter(|m| !m.archived || with_results.contains(&m.id))
                .map(|m| m.spec()),
        );
        Ok(specs)
    }

    /// e1RM of every external-load exercise trained or with marks written by hand.
    pub(crate) fn training_e1rm(&self, offset_min: i32) -> Result<Vec<TrainingE1rm>, AppError> {
        let mut out = Vec::new();
        for id in self.exercise_ids_with_marks()? {
            let (external, increment) = self.external_and_increment(&id)?;
            if !external {
                continue;
            }
            let name = self.with_library(|lib| Ok(lib.exercise(&id).map(|e| e.name.es.clone())))?;
            let progress = self.get_exercise_progress(&id, None)?;
            let points: Vec<(SeriesPoint, E1rmSource)> = progress
                .points
                .iter()
                .filter_map(|p| {
                    Some((
                        SeriesPoint {
                            on: local_date(&p.started_at, offset_min)?.to_string(),
                            at: p.started_at.clone(),
                            value: p.e1rm_kg?,
                            estimated: true,
                        },
                        p.session_id
                            .map(E1rmSource::Workout)
                            .or(p.mark_id.map(E1rmSource::Mark))?,
                    ))
                })
                .collect();
            if !points.is_empty() {
                out.push(TrainingE1rm {
                    exercise_id: id.clone(),
                    name: name.unwrap_or(id),
                    increment_kg: increment,
                    points,
                });
            }
        }
        Ok(out)
    }

    /// e1RM sessions (local date, value) of every trained external-load exercise.
    pub(crate) fn training_series(&self, offset_min: i32) -> Result<Vec<TrainingSeries>, AppError> {
        Ok(self
            .training_e1rm(offset_min)?
            .into_iter()
            .map(|t| {
                let pts = t.points.into_iter().map(|(p, _)| p).collect();
                (t.exercise_id, t.name, t.increment_kg, pts)
            })
            .collect())
    }

    /// Every assessment series of the dashboard: catalog metrics placed by the
    /// dimension map, the user's own metrics by category, one per side, with the
    /// verified threshold and the display increment.
    pub(crate) fn all_assessment_series(
        &self,
        points: &BTreeMap<String, Vec<Point>>,
    ) -> Result<Vec<AssessmentSeries>, AppError> {
        let catalog = AssessmentCatalog::bundled();
        let map = DimensionMap::bundled();
        let with_results: BTreeSet<String> = points.keys().cloned().collect();
        let mut out = Vec::new();
        for spec in self.dashboard_specs(&with_results)? {
            let (dimension, sub) = match catalog.metric(&spec.id) {
                Some(_) => match map.place(&spec.id) {
                    Some((d, s)) => (d, s.to_string()),
                    None => continue,
                },
                None => (
                    DimensionId::for_category(spec.category),
                    CUSTOM_SUBDIMENSION.to_string(),
                ),
            };
            let t = catalog.metric(&spec.id).and_then(|d| threshold(d, catalog));
            let mut series = assessment_series(points.get(&spec.id).map_or(&[][..], |v| v));
            if spec.per_side {
                // A side without results still gets its card (and can get a target).
                for side in [Side::Left, Side::Right] {
                    if !series.iter().any(|(s, _, _)| *s == side) {
                        series.push((side, vec![], false));
                    }
                }
                series.sort_by_key(|(s, _, _)| *s);
            } else if series.is_empty() {
                series.push((Side::None, vec![], false));
            }
            // e1RM tests are shown and compared at the exercise's load increment.
            let increment = match catalog.metric(&spec.id) {
                Some(m) if spec.display_unit == DisplayUnit::Kg => match &m.exercise_id {
                    Some(ex) => Some(self.external_and_increment(ex)?.1),
                    None => None,
                },
                _ => None,
            };
            let source = t
                .as_ref()
                .and_then(|t| catalog.source(&t.source_id))
                .map(|s| short_citation(&s.authors, s.year));
            for (side, pts, excluded) in series {
                out.push(AssessmentSeries {
                    spec: spec.clone(),
                    dimension,
                    subdimension: sub.clone(),
                    threshold: t.clone(),
                    threshold_source: source.clone(),
                    increment_kg: increment,
                    side,
                    points: pts,
                    other_sources_excluded: excluded,
                });
            }
        }
        Ok(out)
    }

    /// Activity and strength trend per region for the local dates `in_range` accepts
    /// (shared by the dashboard and the reports).
    pub(crate) fn regions_for(
        &self,
        in_range: &dyn Fn(&str) -> bool,
        offset: i32,
        points: &BTreeMap<String, Vec<Point>>,
        training: &[TrainingSeries],
    ) -> Result<Vec<RegionStatus>, AppError> {
        let db = self.db()?;
        let catalog = AssessmentCatalog::bundled();
        let in_period =
            |utc: &str| local_date(utc, offset).is_some_and(|d| in_range(&d.to_string()));
        let sets = db.completed_working_sets(None)?;
        let selection = db.get_active_exercise_selection()?;
        self.with_library(|lib| {
            let trained = primary_muscles(
                sets.iter()
                    .filter(|s| in_period(&s.started_at))
                    .map(|s| s.exercise_id.as_str()),
                lib,
            );
            let assessed_exercises: Vec<&str> = points
                .iter()
                .filter(|(_, pts)| pts.iter().any(|p| in_range(&p.performed_on)))
                .filter_map(|(m, _)| catalog.metric(m)?.exercise_id.as_deref())
                .collect();
            let assessed = primary_muscles(assessed_exercises, lib);
            let period_points: BTreeMap<&str, Vec<SeriesPoint>> = training
                .iter()
                .map(|(id, _, _, pts)| {
                    (
                        id.as_str(),
                        pts.iter().filter(|p| in_range(&p.on)).cloned().collect(),
                    )
                })
                .collect();
            let mut refs: BTreeMap<String, ReferenceSeries> = BTreeMap::new();
            for s in selection
                .iter()
                .filter(|s| s.role == body_os_domain::exercise::SelectionRole::Reference)
            {
                let external = body_os_domain::workout::is_external(lib.exercise(&s.exercise_id));
                refs.insert(
                    s.muscle_id.clone(),
                    ReferenceSeries {
                        exercise_id: &s.exercise_id,
                        external,
                        points: period_points.get(s.exercise_id.as_str()).map_or(&[], |v| v),
                    },
                );
            }
            let selected: BTreeSet<String> = db.get_muscle_selection()?.into_iter().collect();
            Ok(region_statuses(
                self.catalog,
                &selected,
                &trained,
                &assessed,
                &refs,
            ))
        })
    }

    pub fn get_dashboard(
        &self,
        period: PeriodKind,
        compare_previous: bool,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<DashboardView, AppError> {
        let offset = validate_offset(utc_offset_min)?;
        let today = self.today(today, now)?;
        let range = PeriodRange::current(period, today);
        let previous = range.previous();
        let prev_for_cards = previous.as_ref().filter(|_| compare_previous);
        let db = self.db()?;
        let catalog = AssessmentCatalog::bundled();
        let map = DimensionMap::bundled();
        let targets = db.active_targets()?;
        let target_for = |kind: TargetKind, id: &str, side: Side| {
            targets
                .iter()
                .find(|t| t.kind == kind && t.ref_id == id && t.side == side)
                .cloned()
        };

        let mut points: BTreeMap<String, Vec<Point>> = BTreeMap::new();
        for (metric, p) in db.comparison_points(None)? {
            points.entry(metric).or_default().push(p);
        }
        let mut cards: Vec<MetricCard> = Vec::new();
        for a in self.all_assessment_series(&points)? {
            let mut card = build_card(
                CardInput {
                    key: series_key(CardSource::Assessment, &a.spec.id, a.side),
                    source: CardSource::Assessment,
                    ref_id: a.spec.id.clone(),
                    side: a.side,
                    name: a.spec.name.clone(),
                    dimension: a.dimension,
                    subdimension: a.subdimension,
                    unit: a.spec.display_unit,
                    direction: a.spec.direction,
                    evidence_class: a.spec.evidence_class,
                    points: a.points.iter().map(to_series).collect(),
                    threshold: a.threshold,
                    increment_kg: a.increment_kg,
                    target: target_for(TargetKind::Assessment, &a.spec.id, a.side),
                    other_sources_excluded: a.other_sources_excluded,
                },
                &range,
                prev_for_cards,
            );
            card.threshold_source = a.threshold_source;
            cards.push(card);
        }

        let (train_dim, train_sub) = map.training_place();
        let training = self.training_series(offset)?;
        for (id, name, increment, pts) in &training {
            cards.push(build_card(
                CardInput {
                    key: series_key(CardSource::Training, id, Side::None),
                    source: CardSource::Training,
                    ref_id: id.clone(),
                    side: Side::None,
                    name: name.clone(),
                    dimension: train_dim,
                    subdimension: train_sub.to_string(),
                    unit: DisplayUnit::Kg,
                    direction: Direction::HigherBetter,
                    evidence_class: EvidenceClass::Estimate,
                    points: pts.clone(),
                    threshold: None,
                    increment_kg: Some(*increment),
                    target: target_for(TargetKind::ExerciseE1rm, id, Side::None),
                    other_sources_excluded: false,
                },
                &range,
                prev_for_cards,
            ));
        }

        let summary = summarize(&cards, map, catalog);

        // Body map: activity and strength trend per region, for the period.
        let regions = self.regions_for(&|d: &str| range.contains(d), offset, &points, &training)?;

        let dimensions = map
            .dimensions
            .iter()
            .map(|d| {
                let mut subs: Vec<SubdimensionView> = d
                    .subdimensions
                    .iter()
                    .map(|s| SubdimensionView {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        in_catalog: !s.metrics.is_empty() || s.training_e1rm,
                        cards: cards
                            .iter()
                            .filter(|c| c.dimension == d.id && c.subdimension == s.id)
                            .cloned()
                            .collect(),
                    })
                    .collect();
                let custom: Vec<MetricCard> = cards
                    .iter()
                    .filter(|c| c.dimension == d.id && c.subdimension == CUSTOM_SUBDIMENSION)
                    .cloned()
                    .collect();
                if !custom.is_empty() {
                    subs.push(SubdimensionView {
                        id: CUSTOM_SUBDIMENSION.into(),
                        name: "Propias".into(),
                        in_catalog: true,
                        cards: custom,
                    });
                }
                DimensionView {
                    id: d.id,
                    name: d.name.clone(),
                    name_en: d.name_en.clone(),
                    subdimensions: subs,
                }
            })
            .collect();

        Ok(DashboardView {
            period: range,
            previous_period: previous,
            dimensions,
            summary,
            regions,
            meta: DashboardMeta::default(),
        })
    }

    pub fn get_muscle_performance(
        &self,
        muscle_id: &str,
        period: PeriodKind,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<MusclePerformance, AppError> {
        check_id(muscle_id, "muscle_id")?;
        if !self
            .catalog
            .regions
            .iter()
            .any(|r| r.muscle_id == muscle_id)
        {
            return Err(ValidationError::new("muscle_id", "Músculo desconocido.").into());
        }
        let offset = validate_offset(utc_offset_min)?;
        let today = self.today(today, now)?;
        let range = PeriodRange::current(period, today);
        let db = self.db()?;
        let catalog = AssessmentCatalog::bundled();
        let exercises: Vec<ActiveSelection> = db
            .get_active_exercise_selection()?
            .into_iter()
            .filter(|s| s.muscle_id == muscle_id)
            .collect();
        let reference_exercise_id = exercises
            .iter()
            .find(|s| s.role == body_os_domain::exercise::SelectionRole::Reference)
            .map(|s| s.exercise_id.clone());

        // Weeks: the last MUSCLE_WEEKS ISO weeks up to today, within the period.
        let this_week = today.week_start();
        let first = range
            .from
            .as_deref()
            .and_then(CivilDate::parse)
            .map(|d| d.week_start());
        let week_starts: Vec<CivilDate> = (0..MUSCLE_WEEKS)
            .rev()
            .map(|i| this_week.add_days(-7 * i))
            .filter(|w| first.is_none_or(|f| *w >= f))
            .collect();
        let sets: Vec<(String, String, u32)> = db
            .completed_working_sets(None)?
            .into_iter()
            .filter_map(|s| {
                let d = local_date(&s.started_at, offset)?;
                Some((d.week_start().to_string(), s.exercise_id, s.sets))
            })
            .collect();
        let done = self.with_library(|lib| Ok(done_volume(muscle_id, &sets, lib)))?;
        let mut weeks = Vec::new();
        for w in week_starts {
            let key = w.to_string();
            // Storage failures are propagated, never shown as "sin plan".
            let planned = Some(self.get_weekly_volume(&key)?)
                .filter(|v| v.basis == VolumeBasis::Scheduled)
                .and_then(|v| v.muscles.into_iter().find(|m| m.muscle_id == muscle_id));
            let (d, i) = done.get(&key).copied().unwrap_or((0, 0));
            weeks.push(WeekSets {
                week_start: key,
                done_direct: d,
                done_indirect: i,
                planned_direct: planned.as_ref().map(|m| m.count.direct),
                planned_indirect: planned.as_ref().map(|m| m.count.indirect),
            });
        }

        let reference = match &reference_exercise_id {
            Some(id) => {
                let mut p = self.get_exercise_progress(id, None)?;
                p.points.retain(|x| {
                    local_date(&x.started_at, offset)
                        .is_some_and(|d| range.contains(&d.to_string()))
                });
                Some(p)
            }
            None => None,
        };

        // Assessment metrics tied to an exercise where this muscle is primary.
        let linked: Vec<&body_os_domain::assessment::MetricDef> = self.with_library(|lib| {
            Ok(catalog
                .metrics
                .iter()
                .filter(|m| {
                    m.exercise_id
                        .as_deref()
                        .and_then(|e| lib.exercise(e))
                        .is_some_and(|e| {
                            e.muscles.iter().any(|x| {
                                x.muscle_id == muscle_id
                                    && x.participation == Participation::Primary
                            })
                        })
                })
                .collect())
        })?;
        let mut assessments = Vec::new();
        for m in &linked {
            let pts = db.comparison_points(Some(&m.id))?;
            let latest = pts
                .iter()
                .map(|(_, p)| p)
                .filter(|p| range.contains(&p.performed_on))
                .max_by(|a, b| a.performed_at.cmp(&b.performed_at));
            let spec = m.spec(catalog.version);
            let increment = match &m.exercise_id {
                Some(ex) if spec.display_unit == DisplayUnit::Kg => {
                    Some(self.external_and_increment(ex)?.1)
                }
                _ => None,
            };
            assessments.push(LinkedAssessment {
                metric_id: m.id.clone(),
                name: spec.name,
                side: latest.map_or(Side::None, |p| p.side),
                display_unit: spec.display_unit,
                evidence_class: spec.evidence_class,
                latest: latest.map(to_series),
                display_step_si: step_si(spec.display_unit, increment),
            });
        }

        let exercise_ids: BTreeSet<&str> =
            exercises.iter().map(|s| s.exercise_id.as_str()).collect();
        let mut targets: Vec<MuscleTarget> = Vec::new();
        for t in db.active_targets()? {
            let item = match t.kind {
                TargetKind::Assessment => {
                    let Some(a) = assessments.iter().find(|a| a.metric_id == t.ref_id) else {
                        continue;
                    };
                    let dir = catalog
                        .metric(&t.ref_id)
                        .map_or(Direction::Neutral, |m| m.spec(catalog.version).direction);
                    let current = a.latest.as_ref().map(|p| p.value);
                    MuscleTarget {
                        name: a.name.clone(),
                        display_unit: a.display_unit,
                        display_step_si: a.display_step_si,
                        status: targets::status(t, current, dir, a.display_step_si),
                    }
                }
                TargetKind::ExerciseE1rm => {
                    if !exercise_ids.contains(t.ref_id.as_str()) {
                        continue;
                    }
                    // Latest e1RM of that same exercise in the period (never another one).
                    let progress = self.get_exercise_progress(&t.ref_id, None)?;
                    let current = progress
                        .points
                        .iter()
                        .rev()
                        .filter(|p| {
                            local_date(&p.started_at, offset)
                                .is_some_and(|d| range.contains(&d.to_string()))
                        })
                        .find_map(|p| p.e1rm_kg);
                    let inc = self.external_and_increment(&t.ref_id)?.1;
                    let step = step_si(DisplayUnit::Kg, Some(inc));
                    let name = self
                        .with_library(|lib| Ok(lib.exercise(&t.ref_id).map(|e| e.name.es.clone())))?
                        .unwrap_or_else(|| t.ref_id.clone());
                    MuscleTarget {
                        name: format!("1RM estimado · {name}"),
                        display_unit: DisplayUnit::Kg,
                        display_step_si: step,
                        status: targets::status(
                            t,
                            current.map(|c| round_to(c, step)),
                            Direction::HigherBetter,
                            step,
                        ),
                    }
                }
            };
            targets.push(item);
        }

        Ok(MusclePerformance {
            muscle_id: muscle_id.to_string(),
            period: range,
            exercises,
            weeks,
            reference_exercise_id,
            reference,
            assessments,
            targets,
        })
    }

    pub fn save_metric_target(
        &self,
        input: TargetInput,
        today: &str,
        now: &str,
    ) -> Result<MetricTarget, AppError> {
        check_id(&input.ref_id, "ref_id")?;
        let today = self.today(today, now)?;
        let db = self.db()?;
        let (input, baseline) = match input.kind {
            TargetKind::Assessment => {
                let spec = self.metric_spec(&input.ref_id, true)?;
                let input = input.validate(spec.range_si, spec.per_side, today)?;
                let baseline = db
                    .comparison_points(Some(&spec.id))?
                    .into_iter()
                    .map(|(_, p)| p)
                    .filter(|p| p.side == input.side)
                    .max_by(|a, b| a.performed_at.cmp(&b.performed_at))
                    .map(|p| p.value);
                (input, baseline)
            }
            TargetKind::ExerciseE1rm => {
                let known = self.with_library(|lib| Ok(lib.exercise(&input.ref_id).is_some()))?;
                if !known {
                    return Err(ValidationError::new("ref_id", "Ejercicio desconocido.").into());
                }
                let (external, _) = self.external_and_increment(&input.ref_id)?;
                if !external {
                    return Err(ValidationError::new(
                        "ref_id",
                        "Solo los ejercicios con carga externa tienen 1RM estimado.",
                    )
                    .into());
                }
                let input = input.validate(E1RM_TARGET_RANGE, false, today)?;
                let baseline = self
                    .get_exercise_progress(&input.ref_id, None)?
                    .points
                    .iter()
                    .rev()
                    .find_map(|p| p.e1rm_kg);
                (input, baseline)
            }
        };
        Ok(db.save_target(&input, baseline, now)?)
    }

    pub fn archive_metric_target(&self, target_id: u32, now: &str) -> Result<(), AppError> {
        if self.db()?.archive_target(target_id, now)? {
            Ok(())
        } else {
            Err(ValidationError::new("target_id", "Objetivo no encontrado o ya archivado.").into())
        }
    }
}

#[tauri::command]
pub fn get_dashboard(
    state: State<'_, AppState>,
    period: PeriodKind,
    compare_previous: bool,
    today: String,
    utc_offset_min: i32,
) -> Result<DashboardView, AppError> {
    state.get_dashboard(period, compare_previous, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn get_muscle_performance(
    state: State<'_, AppState>,
    muscle_id: String,
    period: PeriodKind,
    today: String,
    utc_offset_min: i32,
) -> Result<MusclePerformance, AppError> {
    state.get_muscle_performance(&muscle_id, period, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn save_metric_target(
    state: State<'_, AppState>,
    input: TargetInput,
    today: String,
) -> Result<MetricTarget, AppError> {
    state.save_metric_target(input, &today, &now_utc())
}

#[tauri::command]
pub fn archive_metric_target(state: State<'_, AppState>, target_id: u32) -> Result<(), AppError> {
    state.archive_metric_target(target_id, &now_utc())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::plan::tests::state_with_profile;
    use crate::workout::StartWorkout;
    use body_os_domain::assessment::result::{AttemptInput, Conditions, ResultInput, SideInput};
    use body_os_domain::assessment::{MeasurementSource, TimingMethod};
    use body_os_domain::dashboard::card::ChangeClass;
    use body_os_domain::dashboard::muscle::{Activity, StrengthTrend};
    use body_os_domain::exercise::{SelectionEntry, SelectionRole};
    use body_os_domain::profile::GoalId;
    use body_os_domain::units::WeightUnit;
    use body_os_domain::workout::SetInput;

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn record(s: &AppState, metric: &str, on: &str, side: Side, v: f64) {
        record_timed(s, metric, on, side, v, None);
    }

    fn record_timed(
        s: &AppState,
        metric: &str,
        on: &str,
        side: Side,
        v: f64,
        timing_method: Option<TimingMethod>,
    ) {
        // Maximal tests need the day's pre-test check (assessment-safety).
        s.submit_readiness_check(on.into(), vec![], &format!("{on}T08:00:00Z"))
            .ok();
        s.record_assessment_result(
            ResultInput {
                metric_id: metric.into(),
                performed_at: format!("{on}T09:00:00Z"),
                performed_on: on.into(),
                measurement_source: MeasurementSource::Field,
                sides: vec![SideInput {
                    side,
                    attempts: vec![AttemptInput {
                        value: Some(v),
                        valid: true,
                        ..Default::default()
                    }],
                }],
                body_mass_kg: None,
                external_load_kg: None,
                grip_type: None,
                timing_method,
                conditions: Conditions::default(),
            },
            on.into(),
            None,
            &format!("{on}T12:00:00Z"),
        )
        .unwrap();
    }

    /// One closed free session on `on` with `sets` sets of `exercise` at `load` × 5 RIR 1.
    pub(crate) fn train(s: &AppState, on: &str, exercise: &str, load: f64, sets: usize) {
        s.start_workout(StartWorkout::Free, on, &format!("{on}T10:00:00Z"))
            .unwrap();
        let v = s.add_workout_exercise(exercise).unwrap();
        let mut ids: Vec<u32> = v.session.exercises[0].sets.iter().map(|x| x.id).collect();
        while ids.len() < sets {
            let v = s.add_workout_set(v.session.exercises[0].id).unwrap();
            ids = v.session.exercises[0].sets.iter().map(|x| x.id).collect();
        }
        for id in ids.iter().take(sets) {
            s.complete_workout_set(
                *id,
                SetInput {
                    load: Some(load),
                    unit: WeightUnit::Kg,
                    reps: Some(5),
                    rir: Some(1),
                    ..SetInput::default()
                },
                &format!("{on}T10:05:00Z"),
            )
            .unwrap();
        }
        s.finish_workout(true, &format!("{on}T10:30:00Z")).unwrap();
    }

    fn card<'a>(v: &'a DashboardView, key: &str) -> &'a MetricCard {
        v.dimensions
            .iter()
            .flat_map(|d| &d.subdimensions)
            .flat_map(|s| &s.cards)
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    fn region<'a>(v: &'a DashboardView, id: &str) -> &'a RegionStatus {
        v.regions.iter().find(|r| r.region_id == id).unwrap()
    }

    #[test]
    fn timing_methods_are_not_mixed_and_sides_get_cards() {
        let s = state_with_profile(GoalId::Strength, 5400);
        record_timed(
            &s,
            "sprint-10m",
            "2026-11-02",
            Side::None,
            1.90,
            Some(TimingMethod::VideoApp),
        );
        record_timed(
            &s,
            "sprint-10m",
            "2026-12-01",
            Side::None,
            1.80,
            Some(TimingMethod::Photocells),
        );
        let v = s
            .get_dashboard(PeriodKind::All, false, TODAY, 60, NOW)
            .unwrap();
        let c = card(&v, "assessment:sprint-10m:none");
        assert_eq!(c.points.len(), 1);
        assert!(c.other_sources_excluded);
        assert_eq!(c.classification, ChangeClass::InsufficientData);
        // A per-side metric without results has a card for each side.
        card(&v, "assessment:side-plank:left");
        card(&v, "assessment:side-plank:right");
    }

    #[test]
    fn empty_dashboard_has_no_values_and_no_charts() {
        let s = state_with_profile(GoalId::Strength, 5400);
        s.set_muscle_selection(vec!["soleus".into()], NOW).unwrap();
        let v = s
            .get_dashboard(PeriodKind::All, false, TODAY, 60, NOW)
            .unwrap();
        assert_eq!(v.dimensions.len(), 5);
        let all: Vec<&MetricCard> = v
            .dimensions
            .iter()
            .flat_map(|d| &d.subdimensions)
            .flat_map(|s| &s.cards)
            .collect();
        assert!(all.iter().all(|c| c.points.is_empty()
            && c.current.is_none()
            && c.classification == ChangeClass::NotMeasured));
        assert!(v.summary.improved.is_empty() && v.summary.worsened.is_empty());
        assert!(!v.summary.not_measured.is_empty());
        assert_eq!(region(&v, "soleus").activity, Activity::SelectedUntrained);
        let reactivity = v.dimensions[2]
            .subdimensions
            .iter()
            .find(|s| s.id == "reactivity")
            .unwrap();
        assert!(!reactivity.in_catalog && reactivity.cards.is_empty());
    }

    #[test]
    fn real_data_in_cards_summary_and_map() {
        let s = state_with_profile(GoalId::Strength, 5400);
        record(&s, "body-mass", "2026-11-10", Side::None, 75.0);
        record(&s, "body-mass", "2026-12-09", Side::None, 74.2);
        record(&s, "sprint-10m", "2026-11-01", Side::None, 1.93);
        record(&s, "sprint-10m", "2026-12-01", Side::None, 1.88);
        record(&s, "pull-up-max-reps", "2026-12-02", Side::None, 10.0);
        let v = s
            .get_dashboard(PeriodKind::ThreeMonths, true, TODAY, 60, NOW)
            .unwrap();
        let w = card(&v, "assessment:body-mass:none");
        assert_eq!(w.current.as_ref().unwrap().value, 74.2);
        assert_eq!(w.current.as_ref().unwrap().on, "2026-12-09");
        assert!(w.best.is_none());
        assert_eq!(w.classification, ChangeClass::NeutralChange);
        let sp = card(&v, "assessment:sprint-10m:none");
        assert_eq!(sp.classification, ChangeClass::Improved);
        assert!(v.summary.improved.iter().any(|i| i.card_key == sp.key));
        assert!(v
            .summary
            .neutral_changes
            .iter()
            .any(|i| i.card_key == w.key));
        assert_eq!(region(&v, "latissimus-dorsi").activity, Activity::Assessed);
        // Previous-period comparison is filled when asked.
        assert!(sp.period_compare.is_some());
    }

    #[test]
    fn training_e1rm_card_and_muscle_trend() {
        let s = state_with_profile(GoalId::Strength, 5400);
        s.set_muscle_exercises(
            "pectoralis-major".into(),
            vec![SelectionEntry {
                exercise_id: "barbell-bench-press".into(),
                role: SelectionRole::Reference,
                alternative_for: None,
            }],
            NOW,
        )
        .unwrap();
        for (i, load) in [80.0, 82.5, 85.0, 87.5].iter().enumerate() {
            train(
                &s,
                &format!("2026-11-{:02}", 9 + i * 7),
                "barbell-bench-press",
                *load,
                3,
            );
        }
        let v = s
            .get_dashboard(PeriodKind::ThreeMonths, false, TODAY, 60, NOW)
            .unwrap();
        let c = card(&v, "training:barbell-bench-press");
        assert_eq!(c.points.len(), 4);
        assert_eq!(c.classification, ChangeClass::Improved);
        assert_eq!(c.evidence_class, EvidenceClass::Estimate);
        let chest = region(&v, "pectoralis-major-sternocostal");
        assert_eq!(chest.activity, Activity::Trained);
        assert_eq!(chest.trend, Some(StrengthTrend::Improving));
        // Secondary muscles are not "trained" by it.
        assert_eq!(region(&v, "triceps-brachii").activity, Activity::Unselected);

        let m = s
            .get_muscle_performance("pectoralis-major", PeriodKind::ThreeMonths, TODAY, 60, NOW)
            .unwrap();
        assert_eq!(m.exercises.len(), 1);
        assert_eq!(m.reference.as_ref().unwrap().points.len(), 4);
        let week = m
            .weeks
            .iter()
            .find(|w| w.week_start == "2026-11-30")
            .unwrap();
        assert_eq!(week.done_direct, 3);
        let tri = s
            .get_muscle_performance("triceps-brachii", PeriodKind::ThreeMonths, TODAY, 60, NOW)
            .unwrap();
        assert_eq!(
            tri.weeks
                .iter()
                .find(|w| w.week_start == "2026-11-30")
                .unwrap()
                .done_indirect,
            3
        );
        assert!(tri.exercises.is_empty() && tri.reference.is_none());
    }

    #[test]
    fn muscle_without_data() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let m = s
            .get_muscle_performance("tibialis-anterior", PeriodKind::OneMonth, TODAY, 0, NOW)
            .unwrap();
        assert!(m.exercises.is_empty() && m.assessments.is_empty() && m.targets.is_empty());
        assert!(m
            .weeks
            .iter()
            .all(|w| w.done_direct == 0 && w.done_indirect == 0));
        let err = s
            .get_muscle_performance("not-a-muscle", PeriodKind::OneMonth, TODAY, 0, NOW)
            .unwrap_err();
        assert_eq!(err.field.as_deref(), Some("muscle_id"));
    }

    #[test]
    fn targets_with_baseline_progress_and_edit() {
        let s = state_with_profile(GoalId::Strength, 5400);
        record(&s, "body-mass", "2026-11-01", Side::None, 78.0);
        let input = |v: f64| TargetInput {
            kind: TargetKind::Assessment,
            ref_id: "body-mass".into(),
            side: Side::None,
            value_si: v,
            due_date: Some("2027-03-30".into()),
        };
        let t = s.save_metric_target(input(73.0), TODAY, NOW).unwrap();
        assert_eq!(t.baseline_si, Some(78.0));
        record(&s, "body-mass", "2026-12-09", Side::None, 74.0);
        let v = s
            .get_dashboard(PeriodKind::All, false, TODAY, 0, NOW)
            .unwrap();
        let c = card(&v, "assessment:body-mass:none");
        let st = c.target.as_ref().unwrap();
        assert_eq!(st.progress_pct, Some(80));
        assert!(v.summary.targets_near.iter().any(|t| t.card_key == c.key));
        // Neutral metric with a target: the target sets the direction.
        assert_eq!(c.classification, ChangeClass::Improved);

        let t2 = s.save_metric_target(input(72.0), TODAY, NOW).unwrap();
        assert_ne!(t.id, t2.id);
        assert_eq!(s.db().unwrap().active_targets().unwrap(), vec![t2.clone()]);
        s.archive_metric_target(t2.id, NOW).unwrap();
        assert!(s.archive_metric_target(t2.id, NOW).is_err());

        let err = s.save_metric_target(input(500.0), TODAY, NOW).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("value"));
        let mut past = input(73.0);
        past.due_date = Some("2026-12-01".into());
        assert_eq!(
            s.save_metric_target(past, TODAY, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("due_date")
        );
        let mut e = input(120.0);
        e.kind = TargetKind::ExerciseE1rm;
        e.ref_id = "push-up".into();
        assert_eq!(
            s.save_metric_target(e, TODAY, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("ref_id")
        );
    }

    #[test]
    fn invalid_inputs() {
        let s = state_with_profile(GoalId::Strength, 5400);
        assert_eq!(
            s.get_dashboard(PeriodKind::All, false, TODAY, 2000, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("utc_offset_min")
        );
        assert_eq!(
            s.get_dashboard(PeriodKind::All, false, "2026-01-01", 0, NOW)
                .unwrap_err()
                .field
                .as_deref(),
            Some("today")
        );
    }

    #[test]
    fn dashboard_contract_has_no_score() {
        let s = state_with_profile(GoalId::Strength, 5400);
        record(&s, "sprint-10m", "2026-11-01", Side::None, 1.93);
        record(&s, "sprint-10m", "2026-12-01", Side::None, 1.88);
        let json = serde_json::to_string(
            &s.get_dashboard(PeriodKind::All, true, TODAY, 0, NOW)
                .unwrap(),
        )
        .unwrap();
        for word in ["\"score", "\"average", "\"mean\"", "\"rank", "\"overall"] {
            assert!(!json.contains(word), "{word}");
        }
    }
}
