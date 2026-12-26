//! Monthly and annual reports: generated only from the stored history, saved as an
//! immutable snapshot and exported (PDF, CSV, JSON) through a native save dialog that
//! is opened here, in Rust. The WebView never sees or sends a file path.
//!
//! Every rule lives in `body_os_domain::report` (and the dashboard rules it reuses);
//! this module gathers stored data with the same series the dashboard uses.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use body_os_domain::assessment::compare::Point;
use body_os_domain::assessment::{AssessmentCatalog, Direction, DisplayUnit, EvidenceClass, Side};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::dashboard::card::step_si;
use body_os_domain::dashboard::dimensions::{DimensionMap, CUSTOM_SUBDIMENSION};
use body_os_domain::dashboard::muscle::{done_volume, Activity};
use body_os_domain::dashboard::{local_date, validate_offset, CardSource, TargetKind};
use body_os_domain::report::adherence::count as count_adherence;
use body_os_domain::report::priorities::{priorities, DueItem, PriorityInput};
use body_os_domain::report::sections::METRIC_SECTIONS;
use body_os_domain::report::{
    build_annual, build_monthly, check_month, check_year, csv, record, suggested_file_name,
    weekly_adherence, ExportFormat, GoalRow, MetricSection, MissingRow, Month, MonthTraining,
    MuscleRow, PlannedEntry, RecordItem, Report, ReportKind, ReportMeta, ReportPoint,
    ReportSectionId, ReportSeries, ReportSummary, SeriesInput, SeriesMeta, SessionRow,
    SourceRecord, Span, Subsection, SummaryEntry, TrainingTotals, ValueRule, FORMAT_VERSION,
    MAX_SNAPSHOT_BYTES, MAX_STORED_REPORTS, METRIC_VERSION,
};
use body_os_domain::ValidationError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::{now_utc, AppState};
use crate::dashboard::{series_key, E1rmSource};
use crate::error::AppError;

/// Result of an export: the chosen file's name (never its folder), or None when the
/// dialog was cancelled.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ExportOutcome {
    pub saved: Option<String>,
}

const TRAINING_SUBSECTION: &str = "training-e1rm";
const TRAINING_SUBSECTION_NAME: &str = "1RM estimado en entrenamiento";
/// Origin of the values that come from a mark written by hand.
const MARK_RECORD: &str = "exercise_mark";

/// Local midnight of `date` as a UTC instant, for a zone `offset` minutes east.
fn local_midnight_utc(date: CivilDate, offset: i32) -> String {
    let minutes = -i64::from(offset);
    let day = date.add_days(minutes.div_euclid(24 * 60));
    let m = minutes.rem_euclid(24 * 60);
    format!("{day}T{:02}:{:02}:00Z", m / 60, m % 60)
}

struct Collected {
    series: Vec<(ReportSeries, Vec<ReportPoint>)>,
    sources: BTreeMap<String, SourceRecord>,
}

fn point_record(
    points: &mut BTreeMap<String, SourceRecord>,
    table: &str,
    id: &str,
    key: String,
    on: &str,
    v: f64,
) {
    points.entry(key.clone()).or_insert(SourceRecord {
        key,
        table: table.to_string(),
        id: id.to_string(),
        on: Some(on.to_string()),
        value_si: Some(v),
    });
}

impl AppState {
    pub fn generate_monthly_report(
        &self,
        month: &str,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<ReportMeta, AppError> {
        let offset = validate_offset(utc_offset_min)?;
        let today_d = CivilDate::parse_local_today(today, now)?;
        let m = check_month(month, today_d)?;
        let report = self.build_report(
            ReportKind::Monthly,
            m.to_string(),
            m.span(),
            today_d,
            offset,
            now,
        )?;
        self.save_report(&report)
    }

    pub fn generate_annual_report(
        &self,
        year: i32,
        today: &str,
        utc_offset_min: i32,
        now: &str,
    ) -> Result<ReportMeta, AppError> {
        let offset = validate_offset(utc_offset_min)?;
        let today_d = CivilDate::parse_local_today(today, now)?;
        let y = check_year(year, today_d)?;
        let report = self.build_report(
            ReportKind::Annual,
            format!("{y:04}"),
            body_os_domain::report::period::year_span(y),
            today_d,
            offset,
            now,
        )?;
        self.save_report(&report)
    }

    fn save_report(&self, report: &Report) -> Result<ReportMeta, AppError> {
        if self.db()?.count_reports()? >= MAX_STORED_REPORTS {
            return Err(ValidationError::new(
                "report",
                format!("Hay {MAX_STORED_REPORTS} informes guardados, el máximo. Borra alguno para generar otro."),
            )
            .into());
        }
        let json = serde_json::to_string(report).map_err(|_| AppError::internal())?;
        if json.len() > MAX_SNAPSHOT_BYTES {
            return Err(ValidationError::new(
                "report",
                "El informe supera el tamaño máximo que se puede guardar.",
            )
            .into());
        }
        Ok(self.db()?.insert_report(
            report.kind,
            &report.period,
            &report.generated_at,
            report.format_version,
            report.metric_version,
            &json,
        )?)
    }

    pub fn list_reports(&self) -> Result<Vec<ReportMeta>, AppError> {
        Ok(self.db()?.list_reports()?)
    }

    fn snapshot(&self, report_id: u32) -> Result<String, AppError> {
        self.db()?
            .report_snapshot(report_id)?
            .ok_or_else(|| ValidationError::new("report_id", "Informe no encontrado.").into())
    }

    /// The stored snapshot, never recomputed.
    pub fn get_report(&self, report_id: u32) -> Result<Report, AppError> {
        let json = self.snapshot(report_id)?;
        serde_json::from_str(&json).map_err(|e| {
            eprintln!("[body-os] report {report_id} snapshot unreadable: {e}");
            AppError::internal()
        })
    }

    pub fn delete_report(&self, report_id: u32) -> Result<(), AppError> {
        if self.db()?.delete_report(report_id)? {
            Ok(())
        } else {
            Err(ValidationError::new("report_id", "Informe no encontrado.").into())
        }
    }

    /// (suggested file name, bytes) of an export, from the snapshot only.
    pub fn export_bytes(
        &self,
        report_id: u32,
        format: ExportFormat,
    ) -> Result<(String, Vec<u8>), AppError> {
        let json = self.snapshot(report_id)?;
        let report = self.get_report(report_id)?;
        let name = suggested_file_name(&report.period, format);
        let bytes = match format {
            ExportFormat::Json => json.into_bytes(),
            ExportFormat::Csv => csv::report_csv(&report).into_bytes(),
            ExportFormat::Pdf => body_os_report_pdf::render(&report).map_err(|e| {
                eprintln!("[body-os] pdf: {e}");
                AppError::internal()
            })?,
        };
        Ok((name, bytes))
    }

    fn collect_series(
        &self,
        kind: ReportKind,
        span: Span,
        offset: i32,
        points: &BTreeMap<String, Vec<Point>>,
    ) -> Result<(Collected, Vec<MissingRow>), AppError> {
        let catalog = AssessmentCatalog::bundled();
        let map = DimensionMap::bundled();
        let db = self.db()?;
        let targets = db.active_targets()?;
        let archived: BTreeSet<String> = db
            .list_custom_metrics()?
            .into_iter()
            .filter(|m| m.archived)
            .map(|m| m.id)
            .collect();
        let month = Month::of(span.from);
        let year = span.from.ymd().0;
        let build = |input: SeriesInput| match kind {
            ReportKind::Monthly => build_monthly(input, month),
            ReportKind::Annual => build_annual(input, year),
        };
        let mut out = Collected {
            series: vec![],
            sources: BTreeMap::new(),
        };
        let mut missing = Vec::new();
        for a in self.all_assessment_series(points)? {
            let (section, sub_name) = match catalog.metric(&a.spec.id) {
                Some(_) => (
                    ReportSectionId::for_subdimension(a.dimension, &a.subdimension),
                    map.dimensions
                        .iter()
                        .flat_map(|d| &d.subdimensions)
                        .find(|s| s.id == a.subdimension)
                        .map_or(a.subdimension.clone(), |s| s.name.clone()),
                ),
                None => (
                    ReportSectionId::for_category(a.spec.category),
                    "Propias".to_string(),
                ),
            };
            let target = targets
                .iter()
                .find(|t| {
                    t.kind == TargetKind::Assessment && t.ref_id == a.spec.id && t.side == a.side
                })
                .cloned();
            let pts: Vec<ReportPoint> = a
                .points
                .iter()
                .map(|p| ReportPoint {
                    on: p.performed_on.clone(),
                    at: p.performed_at.clone(),
                    value: p.value,
                    estimated: p.value_kind == body_os_domain::assessment::ValueKind::Estimated,
                    record: format!("assessment_measurement:{}:{}", p.group_id, p.side.as_id()),
                })
                .collect();
            let meta = SeriesMeta {
                key: series_key(CardSource::Assessment, &a.spec.id, a.side),
                source: CardSource::Assessment,
                ref_id: a.spec.id.clone(),
                side: a.side,
                name: a.spec.name.clone(),
                section,
                subdimension: a.subdimension.clone(),
                subdimension_name: sub_name.clone(),
                unit: a.spec.display_unit,
                direction: a.spec.direction,
                evidence_class: a.spec.evidence_class,
                value_rule: ValueRule::Latest,
                display_step_si: step_si(a.spec.display_unit, a.increment_kg),
                threshold: a.threshold.clone(),
                threshold_source: a.threshold_source.clone(),
                target_si: target.as_ref().map(|t| t.value_si),
                target_due: target.as_ref().and_then(|t| t.due_date.clone()),
                other_sources_excluded: a.other_sources_excluded,
            };
            let built = build(SeriesInput {
                meta,
                points: pts.clone(),
                target,
            });
            match built {
                Some(s) => out.series.push((s, pts)),
                None => {
                    let retired = catalog.metric(&a.spec.id).is_some_and(|m| m.deprecated)
                        || archived.contains(&a.spec.id);
                    if !retired {
                        missing.push(MissingRow {
                            section,
                            dimension: a.dimension,
                            subdimension_name: sub_name,
                            metric_id: Some(a.spec.id.clone()),
                            name: a.spec.name.clone(),
                            side: a.side,
                            last_on: a.points.iter().map(|p| p.performed_on.clone()).max(),
                        });
                    }
                }
            }
        }
        // Subdimensions without any catalog metric.
        for d in &map.dimensions {
            for s in d
                .subdimensions
                .iter()
                .filter(|s| s.metrics.is_empty() && !s.training_e1rm)
            {
                missing.push(MissingRow {
                    section: ReportSectionId::for_subdimension(d.id, &s.id),
                    dimension: d.id,
                    subdimension_name: s.name.clone(),
                    metric_id: None,
                    name: s.name.clone(),
                    side: Side::None,
                    last_on: None,
                });
            }
        }
        for t in self.training_e1rm(offset)? {
            let target = targets
                .iter()
                .find(|x| x.kind == TargetKind::ExerciseE1rm && x.ref_id == t.exercise_id)
                .cloned();
            let pts: Vec<ReportPoint> = t
                .points
                .iter()
                .map(|(p, source)| ReportPoint {
                    on: p.on.clone(),
                    at: p.at.clone(),
                    value: p.value,
                    estimated: true,
                    record: match source {
                        E1rmSource::Workout(id) => format!("workout_e1rm:{id}:{}", t.exercise_id),
                        E1rmSource::Mark(id) => format!("{MARK_RECORD}:{id}:{}", t.exercise_id),
                    },
                })
                .collect();
            let meta = SeriesMeta {
                key: series_key(CardSource::Training, &t.exercise_id, Side::None),
                source: CardSource::Training,
                ref_id: t.exercise_id.clone(),
                side: Side::None,
                name: t.name.clone(),
                section: ReportSectionId::Strength,
                subdimension: TRAINING_SUBSECTION.into(),
                subdimension_name: TRAINING_SUBSECTION_NAME.into(),
                unit: DisplayUnit::Kg,
                direction: Direction::HigherBetter,
                evidence_class: EvidenceClass::Estimate,
                value_rule: ValueRule::BestOfMonth,
                display_step_si: step_si(DisplayUnit::Kg, Some(t.increment_kg)),
                threshold: None,
                threshold_source: None,
                target_si: target.as_ref().map(|x| x.value_si),
                target_due: target.as_ref().and_then(|x| x.due_date.clone()),
                other_sources_excluded: false,
            };
            if let Some(s) = build(SeriesInput {
                meta,
                points: pts.clone(),
                target,
            }) {
                out.series.push((s, pts));
            }
        }
        // Source records of every value shown.
        for (s, _) in &out.series {
            let used = s
                .points
                .iter()
                .chain(s.value.iter())
                .chain(s.comparisons.iter().filter_map(|c| c.point.as_ref()))
                .chain(s.monthly_values.iter().filter_map(|m| m.point.as_ref()))
                .chain(s.best_in_period.iter());
            for p in used {
                let (table, id) = match s.meta.source {
                    CardSource::Assessment => (
                        "assessment_measurement",
                        p.record.split(':').nth(1).unwrap_or("").to_string(),
                    ),
                    CardSource::Training => (
                        if p.record.starts_with(MARK_RECORD) {
                            MARK_RECORD
                        } else {
                            "workout_session"
                        },
                        p.record.split(':').nth(1).unwrap_or("").to_string(),
                    ),
                };
                point_record(
                    &mut out.sources,
                    table,
                    &id,
                    p.record.clone(),
                    &p.on,
                    p.value,
                );
            }
        }
        Ok((out, missing))
    }

    fn build_report(
        &self,
        kind: ReportKind,
        period: String,
        span: Span,
        today: CivilDate,
        offset: i32,
        now: &str,
    ) -> Result<Report, AppError> {
        let db = self.db()?;
        let map = DimensionMap::bundled();
        let data_until = span.to.min(today);
        let in_span = |on: &str| span.contains(on);

        let mut points: BTreeMap<String, Vec<Point>> = BTreeMap::new();
        for (metric, p) in db.comparison_points(None)? {
            points.entry(metric).or_default().push(p);
        }
        let (collected, missing) = self.collect_series(kind, span, offset, &points)?;
        let mut sources = collected.sources;

        // Metric sections, in report order, with the map's subdimensions.
        let mut sections: Vec<MetricSection> = Vec::new();
        for sec in METRIC_SECTIONS {
            let mut subs: Vec<Subsection> = Vec::new();
            if sec == ReportSectionId::Strength {
                subs.push(Subsection {
                    id: TRAINING_SUBSECTION.into(),
                    name: TRAINING_SUBSECTION_NAME.into(),
                    in_catalog: true,
                    series: vec![],
                });
            }
            for d in &map.dimensions {
                for s in d
                    .subdimensions
                    .iter()
                    .filter(|s| ReportSectionId::for_subdimension(d.id, &s.id) == sec)
                {
                    subs.push(Subsection {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        in_catalog: !s.metrics.is_empty() || s.training_e1rm,
                        series: vec![],
                    });
                }
            }
            subs.push(Subsection {
                id: CUSTOM_SUBDIMENSION.into(),
                name: "Propias".into(),
                in_catalog: true,
                series: vec![],
            });
            for (s, _) in collected
                .series
                .iter()
                .filter(|(s, _)| s.meta.section == sec)
            {
                if let Some(sub) = subs.iter_mut().find(|x| x.id == s.meta.subdimension) {
                    sub.series.push(s.clone());
                }
            }
            subs.retain(|s| !s.series.is_empty() || !s.in_catalog);
            sections.push(MetricSection {
                id: sec,
                title: sec.title().to_string(),
                subsections: subs,
            });
        }

        // Records of the period.
        let records: Vec<RecordItem> = collected
            .series
            .iter()
            .filter_map(|(s, history)| record(s, history, &span.from.to_string()))
            .collect();

        // Sessions of the period (local dates).
        let from_utc = local_midnight_utc(span.from, offset);
        let to_utc = local_midnight_utc(span.to.add_days(1), offset);
        let sessions: Vec<SessionRow> = db
            .report_sessions(&from_utc, &to_utc)?
            .into_iter()
            .filter_map(|s| {
                let on = local_date(&s.started_at, offset)?.to_string();
                in_span(&on).then(|| SessionRow {
                    session_id: s.id,
                    on,
                    started_at: s.started_at,
                    title: s.title,
                    status: s.status,
                    duration_s: s.duration_s,
                    working_sets: s.working_sets,
                    exercises: s.exercises,
                    record: format!("workout_session:{}", s.id),
                })
            })
            .collect();
        for s in &sessions {
            sources.entry(s.record.clone()).or_insert(SourceRecord {
                key: s.record.clone(),
                table: "workout_session".into(),
                id: s.session_id.to_string(),
                on: Some(s.on.clone()),
                value_si: None,
            });
        }

        // Calendar: weekly adherence (monthly) or per month (annual).
        let entries = db.calendar_entries(span.from, span.to.add_days(1))?;
        for e in &entries {
            let key = format!("calendar_entry:{}", e.id);
            sources.entry(key.clone()).or_insert(SourceRecord {
                key,
                table: "calendar_entry".into(),
                id: e.id.to_string(),
                on: Some(e.date.clone()),
                value_si: None,
            });
        }
        let planned: Vec<PlannedEntry> = entries
            .iter()
            .filter_map(|e| {
                Some(PlannedEntry {
                    date: CivilDate::parse(&e.date)?,
                    kind: e.kind,
                    status: e.status,
                })
            })
            .collect();
        let (adherence, months) = match kind {
            ReportKind::Monthly => (weekly_adherence(&planned, span, data_until), vec![]),
            ReportKind::Annual => {
                let year = span.from.ymd().0;
                let months = (1..=12)
                    .map(|m| {
                        let month = Month { year, month: m };
                        let w = count_adherence(&planned, month.span(), data_until);
                        let rows: Vec<SessionRow> = sessions
                            .iter()
                            .filter(|s| month.contains(&s.on))
                            .cloned()
                            .collect();
                        MonthTraining {
                            month: month.to_string(),
                            totals: TrainingTotals::of(&rows),
                            planned: w.planned,
                            completed: w.completed,
                        }
                    })
                    .collect();
                (vec![], months)
            }
        };

        // Muscles: done volume and the body map state for the period.
        let training = self.training_series(offset)?;
        let regions = self.regions_for(&in_span, offset, &points, &training)?;
        let sets: Vec<(String, String, u32)> = db
            .completed_working_sets(None)?
            .into_iter()
            .filter_map(|s| {
                let d = local_date(&s.started_at, offset)?.to_string();
                in_span(&d).then(|| ("period".to_string(), s.exercise_id, s.sets))
            })
            .collect();
        let muscles: Vec<MuscleRow> = self.with_library(|lib| {
            Ok(regions
                .iter()
                .filter_map(|r| {
                    let region = self.catalog.regions.iter().find(|x| x.id == r.region_id)?;
                    let (direct, indirect) = done_volume(&r.muscle_id, &sets, lib)
                        .get("period")
                        .copied()
                        .unwrap_or((0, 0));
                    (direct + indirect > 0 || r.activity != Activity::Unselected).then(|| {
                        MuscleRow {
                            region_id: r.region_id.clone(),
                            muscle_id: r.muscle_id.clone(),
                            name: region.common_name.es.clone(),
                            direct_sets: direct,
                            indirect_sets: indirect,
                            activity: r.activity,
                            trend: r.trend,
                            trend_reason: r.trend_reason,
                            reference_exercise_id: r.reference_exercise_id.clone(),
                            reference_sessions: r.sessions,
                        }
                    })
                })
                .collect())
        })?;

        // Goals: state at generation, activity of the period.
        let summaries = self.list_goals(&today.to_string(), offset, now)?;
        let in_span_utc =
            |utc: &str| local_date(utc, offset).is_some_and(|d| in_span(&d.to_string()));
        let mut goals: Vec<GoalRow> = Vec::new();
        for g in summaries {
            let r = &g.goal;
            let created_on = local_date(&r.created_at, offset).map(|d| d.to_string());
            if created_on
                .as_deref()
                .is_some_and(|c| c > span.to.to_string().as_str())
            {
                continue;
            }
            let attempts: Vec<_> = db
                .goal_attempts(r.id)?
                .into_iter()
                .filter(|a| in_span(&a.performed_on))
                .collect();
            let stages_in: Vec<String> = db
                .goal_stages(r.id)?
                .into_iter()
                .filter(|s| s.reached_at.as_deref().is_some_and(in_span_utc))
                .map(|s| s.name)
                .collect();
            let completed_in = r.completed_at.as_deref().is_some_and(in_span_utc);
            let open = r.status.is_open();
            if !open && !completed_in && attempts.is_empty() && stages_in.is_empty() {
                continue;
            }
            let record = format!("goal:{}", r.id);
            sources.entry(record.clone()).or_insert(SourceRecord {
                key: record.clone(),
                table: "goal".into(),
                id: r.id.to_string(),
                on: created_on.clone(),
                value_si: g.current_si,
            });
            goals.push(GoalRow {
                goal_id: r.id,
                title: r.title.clone(),
                kind: r.kind,
                priority: r.priority,
                status: r.status,
                state: g.state,
                progress_pct: g.progress_pct,
                display_unit: g.display_unit,
                display_step_si: g.display_step_si,
                start_si: g.start_si,
                current_si: g.current_si,
                target_si: g.target_si,
                stages_reached: g.skill.as_ref().map(|s| s.reached),
                stages_total: g.skill.as_ref().map(|s| s.total),
                due_date: g.due_date.clone(),
                created_at: r.created_at.clone(),
                completed_at: r.completed_at.clone(),
                completed_in_period: completed_in,
                attempts_in_period: attempts.len() as u32,
                successful_attempts_in_period: attempts.iter().filter(|a| a.success).count() as u32,
                stages_reached_in_period: stages_in,
                record,
            });
        }

        // Summary: lists against the main reference, never a score.
        let changes: Vec<SummaryEntry> = sections
            .iter()
            .flat_map(|s| &s.subsections)
            .flat_map(|s| &s.series)
            .filter_map(|s| {
                Some(SummaryEntry {
                    series_key: s.meta.key.clone(),
                    name: series_title(s),
                    section: s.meta.section,
                    assessed: s.comparisons.first()?.assessed.clone(),
                })
            })
            .collect();
        let results = points
            .values()
            .flatten()
            .filter(|p| in_span(&p.performed_on))
            .count() as u32;
        let weeks_planned: u32 = match kind {
            ReportKind::Monthly => adherence.iter().map(|w| w.planned).sum(),
            ReportKind::Annual => months.iter().map(|m| m.planned).sum(),
        };
        let weeks_completed: u32 = match kind {
            ReportKind::Monthly => adherence.iter().map(|w| w.completed).sum(),
            ReportKind::Annual => months.iter().map(|m| m.completed).sum(),
        };
        let summary = ReportSummary {
            training: TrainingTotals::of(&sessions),
            planned: weeks_planned,
            completed_planned: weeks_completed,
            results,
            goals_completed: goals.iter().filter(|g| g.completed_in_period).count() as u32,
            records: records.len() as u32,
            changes,
        };

        // Próximas prioridades.
        let goals_due: Vec<DueItem> = goals
            .iter()
            .filter(|g| g.status.is_open())
            .filter_map(|g| {
                Some(DueItem {
                    subject: g.title.clone(),
                    due: g.due_date.clone()?,
                    reference: g.record.clone(),
                })
            })
            .collect();
        let targets_due: Vec<DueItem> = collected
            .series
            .iter()
            .filter_map(|(s, _)| {
                Some(DueItem {
                    subject: series_title(s),
                    due: s.meta.target_due.clone()?,
                    reference: s.meta.key.clone(),
                })
            })
            .collect();
        let until = data_until.to_string();
        let last_measure: Vec<(ReportSectionId, Option<String>)> = METRIC_SECTIONS
            .iter()
            .map(|sec| {
                let mut last: Option<String> = None;
                for (s, history) in collected
                    .series
                    .iter()
                    .filter(|(s, _)| s.meta.section == *sec)
                {
                    let _ = s;
                    for p in history.iter().filter(|p| p.on <= until) {
                        if last.as_deref().is_none_or(|l| p.on.as_str() > l) {
                            last = Some(p.on.clone());
                        }
                    }
                }
                // Assessment series without a value in the period still count.
                for (m, pts) in &points {
                    let Some(sec_of) = section_of_metric(self, m) else {
                        continue;
                    };
                    if sec_of != *sec {
                        continue;
                    }
                    for p in pts.iter().filter(|p| p.performed_on <= until) {
                        if last.as_deref().is_none_or(|l| p.performed_on.as_str() > l) {
                            last = Some(p.performed_on.clone());
                        }
                    }
                }
                (*sec, last)
            })
            .collect();
        let priorities = priorities(&PriorityInput {
            data_until,
            goals_due: &goals_due,
            targets_due: &targets_due,
            changes: &summary.changes,
            last_measure: &last_measure,
            weeks: &adherence,
        });

        Ok(Report {
            format_version: FORMAT_VERSION,
            metric_version: METRIC_VERSION,
            kind,
            period,
            period_from: span.from.to_string(),
            period_to: span.to.to_string(),
            data_until: data_until.to_string(),
            generated_at: now.to_string(),
            utc_offset_min: offset,
            weight_unit: db.weight_unit()?,
            summary,
            sessions,
            adherence,
            months,
            sections,
            muscles,
            regions,
            goals,
            records,
            missing,
            priorities,
            sources: sources.into_values().collect(),
        })
    }
}

fn section_of_metric(state: &AppState, metric_id: &str) -> Option<ReportSectionId> {
    let catalog = AssessmentCatalog::bundled();
    match catalog.metric(metric_id) {
        Some(_) => {
            let (d, s) = DimensionMap::bundled().place(metric_id)?;
            Some(ReportSectionId::for_subdimension(d, s))
        }
        None => state
            .db()
            .ok()?
            .custom_metric(metric_id)
            .ok()
            .flatten()
            .map(|m| ReportSectionId::for_category(m.category)),
    }
}

/// "Prensión manual · izquierdo".
fn series_title(s: &ReportSeries) -> String {
    match s.meta.side {
        Side::None => s.meta.name.clone(),
        Side::Left => format!("{} · izquierdo", s.meta.name),
        Side::Right => format!("{} · derecho", s.meta.name),
    }
}

/// The path to write: the one confirmed in the dialog. A name without extension gets
/// the format's one only if that file does not exist yet, so nothing is overwritten
/// that the dialog did not confirm; any other extension is refused.
fn export_path(mut path: PathBuf, format: ExportFormat) -> Result<PathBuf, ValidationError> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(format.extension()) => Ok(path),
        Some(_) => Err(ValidationError::new(
            "export",
            format!(
                "El nombre del archivo debe terminar en .{}.",
                format.extension()
            ),
        )),
        None => {
            let mut name = path
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_default();
            name.push(".");
            name.push(format.extension());
            path.set_file_name(name);
            if path.exists() {
                Err(ValidationError::new(
                    "export",
                    "Ya existe un archivo con ese nombre: elige otro.",
                ))
            } else {
                Ok(path)
            }
        }
    }
}

/// Writes to a temporary file in the same folder and renames it: no half-written file
/// is ever left under the chosen name.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8], random: [u8; 8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let tmp = dir.join(format!(".body-os-export-{suffix}.tmp"));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

static EXPORT_BUSY: AtomicBool = AtomicBool::new(false);

struct ExportGuard;

impl ExportGuard {
    fn acquire() -> Option<Self> {
        EXPORT_BUSY
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| ExportGuard)
    }
}

impl Drop for ExportGuard {
    fn drop(&mut self) {
        EXPORT_BUSY.store(false, Ordering::SeqCst);
    }
}

fn format_label(f: ExportFormat) -> &'static str {
    match f {
        ExportFormat::Pdf => "Documento PDF",
        ExportFormat::Csv => "Tabla CSV",
        ExportFormat::Json => "Datos JSON",
    }
}

// --- tauri commands (begin) ---
// Off the main thread: building or reading a snapshot can take a moment.
#[tauri::command(async)]
pub fn generate_monthly_report(
    state: State<'_, AppState>,
    month: String,
    today: String,
    utc_offset_min: i32,
) -> Result<ReportMeta, AppError> {
    state.generate_monthly_report(&month, &today, utc_offset_min, &now_utc())
}

// Off the main thread: building or reading a snapshot can take a moment.
#[tauri::command(async)]
pub fn generate_annual_report(
    state: State<'_, AppState>,
    year: i32,
    today: String,
    utc_offset_min: i32,
) -> Result<ReportMeta, AppError> {
    state.generate_annual_report(year, &today, utc_offset_min, &now_utc())
}

#[tauri::command]
pub fn list_reports(state: State<'_, AppState>) -> Result<Vec<ReportMeta>, AppError> {
    state.list_reports()
}

// Off the main thread: building or reading a snapshot can take a moment.
#[tauri::command(async)]
pub fn get_report(state: State<'_, AppState>, report_id: u32) -> Result<Report, AppError> {
    state.get_report(report_id)
}

#[tauri::command]
pub fn delete_report(state: State<'_, AppState>, report_id: u32) -> Result<(), AppError> {
    state.delete_report(report_id)
}

/// Builds the file from the snapshot, then opens the native save dialog from Rust
/// (async command: the blocking dialog must not run on the main thread). Returns only
/// the chosen file's name.
#[tauri::command]
pub async fn export_report(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    report_id: u32,
    format: ExportFormat,
) -> Result<ExportOutcome, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let Some(_busy) = ExportGuard::acquire() else {
        return Err(ValidationError::new("export", "Ya hay una exportación en curso.").into());
    };
    let (name, bytes) = state.export_bytes(report_id, format)?;
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Exportar informe")
        .set_file_name(&name)
        .add_filter(format_label(format), &[format.extension()])
        .blocking_save_file();
    let Some(picked) = picked else {
        return Ok(ExportOutcome { saved: None });
    };
    let path = picked
        .into_path()
        .map_err(|_| AppError::from(ValidationError::new("export", "Ubicación no admitida.")))?;
    let path = export_path(path, format)?;
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|_| AppError::internal())?;
    write_atomic(&path, &bytes, random).map_err(|e| {
        eprintln!("[body-os] export write failed: {e}");
        AppError::from(ValidationError::new(
            "export",
            "No se ha podido guardar el archivo en esa ubicación.",
        ))
    })?;
    Ok(ExportOutcome {
        saved: path.file_name().map(|n| n.to_string_lossy().into_owned()),
    })
}
// --- tauri commands (end) ---

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::tests::train;
    use crate::error::AppErrorKind;
    use crate::plan::tests::state_with_profile;
    use body_os_domain::assessment::result::{AttemptInput, Conditions, ResultInput, SideInput};
    use body_os_domain::assessment::{MeasurementSource, TimingMethod};
    use body_os_domain::profile::GoalId;
    use body_os_domain::report::series::ReferenceId;
    use body_os_domain::report::status::ReportStatus;

    const TODAY: &str = "2026-12-10";
    const NOW: &str = "2026-12-10T12:00:00Z";

    fn measure(s: &AppState, metric: &str, on: &str, v: f64, supersedes: Option<u32>) -> u32 {
        measure_side(s, metric, on, Side::None, v, supersedes, None)
    }

    fn measure_side(
        s: &AppState,
        metric: &str,
        on: &str,
        side: Side,
        v: f64,
        supersedes: Option<u32>,
        timing_method: Option<TimingMethod>,
    ) -> u32 {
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
            supersedes,
            &format!("{on}T12:00:00Z"),
        )
        .unwrap()
        .measurement
        .id
    }

    fn series<'a>(r: &'a Report, key: &str) -> &'a ReportSeries {
        r.sections
            .iter()
            .flat_map(|s| &s.subsections)
            .flat_map(|s| &s.series)
            .find(|s| s.meta.key == key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    #[test]
    fn monthly_report_from_history_compares_with_previous_month() {
        let s = state_with_profile(GoalId::Strength, 5400);
        measure(&s, "sprint-10m", "2026-10-05", 1.93, None);
        measure(&s, "sprint-10m", "2026-11-12", 1.88, None);
        train(&s, "2026-11-03", "barbell-bench-press", 80.0, 3);
        train(&s, "2026-11-20", "barbell-bench-press", 85.0, 3);
        let meta = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        assert_eq!(meta.kind, ReportKind::Monthly);
        let r = s.get_report(meta.id).unwrap();
        assert_eq!(r.period, "2026-11");
        assert_eq!(r.summary.training.sessions, 2);
        assert_eq!(r.sessions.len(), 2);
        let sp = series(&r, "assessment:sprint-10m:none");
        let prev = sp
            .comparisons
            .iter()
            .find(|c| c.reference == ReferenceId::PreviousMonth)
            .unwrap();
        // Faster sprint, no verified reliability: improvement tagged as such.
        assert_eq!(prev.assessed.status, ReportStatus::Improved);
        assert!(!prev.assessed.reliability_known);
        let year = sp
            .comparisons
            .iter()
            .find(|c| c.reference == ReferenceId::TwelveMonths)
            .unwrap();
        assert_eq!(year.assessed.status, ReportStatus::InsufficientData);
        // No global score anywhere in the snapshot.
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains("score"));
        assert!(!r.sources.is_empty());
    }

    #[test]
    fn stored_report_does_not_change_after_a_correction() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let id = measure(&s, "body-mass", "2026-11-10", 75.0, None);
        let meta = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        let before = s.export_bytes(meta.id, ExportFormat::Json).unwrap().1;
        measure(&s, "body-mass", "2026-11-10", 74.0, Some(id));
        let after = s.export_bytes(meta.id, ExportFormat::Json).unwrap().1;
        assert_eq!(before, after);
        let r = s.get_report(meta.id).unwrap();
        let v = series(&r, "assessment:body-mass:none")
            .value
            .as_ref()
            .unwrap();
        assert_eq!(v.value, 75.0);
        // A new report sees the correction.
        let m2 = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        let r2 = s.get_report(m2.id).unwrap();
        let v2 = series(&r2, "assessment:body-mass:none")
            .value
            .as_ref()
            .unwrap();
        assert_eq!(v2.value, 74.0);
        assert_eq!(s.list_reports().unwrap().len(), 2);
    }

    #[test]
    fn exports_json_csv_and_pdf_from_the_snapshot() {
        let s = state_with_profile(GoalId::Strength, 5400);
        measure(&s, "body-mass", "2026-11-10", 75.0, None);
        let meta = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        let (name, json) = s.export_bytes(meta.id, ExportFormat::Json).unwrap();
        assert_eq!(name, "plan-os-informe-2026-11.json");
        let back: Report = serde_json::from_slice(&json).unwrap();
        assert_eq!(back, s.get_report(meta.id).unwrap());
        let (_, csv) = s.export_bytes(meta.id, ExportFormat::Csv).unwrap();
        assert!(csv.starts_with("\u{feff}".as_bytes()));
        let (_, pdf) = s.export_bytes(meta.id, ExportFormat::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn annual_report_and_period_validation() {
        let s = state_with_profile(GoalId::Strength, 5400);
        measure(&s, "body-mass", "2026-02-10", 78.0, None);
        measure(&s, "body-mass", "2026-06-10", 76.0, None);
        measure(&s, "body-mass", "2026-11-10", 75.0, None);
        let meta = s.generate_annual_report(2026, TODAY, 60, NOW).unwrap();
        let r = s.get_report(meta.id).unwrap();
        assert_eq!(r.kind, ReportKind::Annual);
        assert_eq!(r.months.len(), 12);
        let bm = series(&r, "assessment:body-mass:none");
        assert!(bm.trend.is_some());
        for bad in ["2027-01", "2026-13", "1999-12", "2026-1", "x"] {
            let e = s.generate_monthly_report(bad, TODAY, 60, NOW).unwrap_err();
            assert_eq!(e.kind, AppErrorKind::Validation, "{bad}");
        }
        assert!(s.generate_annual_report(2027, TODAY, 60, NOW).is_err());
        assert!(s
            .generate_monthly_report("2026-11", TODAY, 9999, NOW)
            .is_err());
    }

    #[test]
    fn delete_removes_only_that_report() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let a = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        let b = s
            .generate_monthly_report("2026-10", TODAY, 60, NOW)
            .unwrap();
        s.delete_report(a.id).unwrap();
        let list = s.list_reports().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, b.id);
        assert!(s.get_report(a.id).is_err());
        assert!(s.delete_report(a.id).is_err());
        assert!(s.export_bytes(a.id, ExportFormat::Pdf).is_err());
    }

    #[test]
    fn write_atomic_replaces_and_cleans_up() {
        let dir = std::env::temp_dir().join(format!("bodyos-report-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.csv");
        std::fs::write(&p, b"old").unwrap();
        write_atomic(&p, b"new", [1; 8]).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        // Missing folder: error and nothing left behind.
        assert!(write_atomic(&dir.join("nope/x.csv"), b"x", [2; 8]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sections_cover_training_muscles_goals_and_missing_metrics() {
        use body_os_domain::goals::{GoalCategory, GoalInput, GoalKind, GoalPriority, GoalStatus};
        let s = state_with_profile(GoalId::Strength, 5400);
        train(&s, "2026-12-02", "barbell-bench-press", 80.0, 4);
        train(&s, "2026-12-05", "barbell-bench-press", 82.5, 4);
        measure_side(
            &s,
            "grip-strength",
            "2026-12-03",
            Side::Left,
            46.0,
            None,
            None,
        );
        let g = s
            .create_goal(
                GoalInput {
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
                },
                TODAY,
                60,
                NOW,
            )
            .unwrap();
        s.set_goal_status(g.summary.goal.id, GoalStatus::Completed, TODAY, 60, NOW)
            .unwrap();
        let meta = s
            .generate_monthly_report("2026-12", TODAY, 60, NOW)
            .unwrap();
        let r = s.get_report(meta.id).unwrap();
        // Current month: data up to today, sessions listed with their local date.
        assert_eq!(r.data_until, TODAY);
        let days: Vec<&str> = r.sessions.iter().map(|x| x.on.as_str()).collect();
        assert_eq!(days, ["2026-12-02", "2026-12-05"]);
        assert_eq!(r.summary.training.working_sets, 8);
        // Strength from two origins, never mixed: the test and the training e1RM.
        let strength = r
            .sections
            .iter()
            .find(|x| x.id == ReportSectionId::Strength)
            .unwrap();
        let keys: Vec<&str> = strength
            .subsections
            .iter()
            .flat_map(|x| &x.series)
            .map(|x| x.meta.key.as_str())
            .collect();
        assert!(
            keys.iter()
                .any(|k| k.starts_with("training:barbell-bench-press")),
            "{keys:?}"
        );
        assert!(
            keys.iter()
                .any(|k| k.starts_with("assessment:grip-strength")),
            "{keys:?}"
        );
        // The chest gets its direct sets of the month.
        let chest = r
            .muscles
            .iter()
            .find(|m| m.muscle_id == "pectoralis-major")
            .unwrap();
        assert_eq!(chest.direct_sets, 8);
        // Goal completed in the period.
        let goal = r.goals.iter().find(|x| x.title == "L-sit").unwrap();
        assert!(goal.completed_in_period);
        assert_eq!(r.summary.goals_completed, 1);
        // VO2max was never measured: listed as missing; a subdimension without a
        // catalog metric is listed with no metric.
        assert!(r.missing.iter().any(|m| m
            .metric_id
            .as_deref()
            .is_some_and(|id| id.starts_with("vo2max"))));
        for sub in r
            .sections
            .iter()
            .flat_map(|x| &x.subsections)
            .filter(|x| !x.in_catalog)
        {
            assert!(sub.series.is_empty());
            assert!(r
                .missing
                .iter()
                .any(|m| m.metric_id.is_none() && m.subdimension_name == sub.name));
        }
        // An empty month says so per section and has nothing to compare.
        let e = s
            .generate_monthly_report("2025-03", TODAY, 60, NOW)
            .unwrap();
        let e = s.get_report(e.id).unwrap();
        assert!(e.sessions.is_empty());
        assert!(e.sections.iter().all(|x| !x.has_data()));
        assert!(e.records.is_empty());
    }

    #[test]
    fn timing_methods_are_not_mixed() {
        let s = state_with_profile(GoalId::Strength, 5400);
        let sprint = |on, v, t| measure_side(&s, "sprint-10m", on, Side::None, v, None, Some(t));
        sprint("2026-10-08", 1.95, TimingMethod::Photocells);
        sprint("2026-11-12", 1.88, TimingMethod::VideoApp);
        let meta = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap();
        let r = s.get_report(meta.id).unwrap();
        let sp = series(&r, "assessment:sprint-10m:none");
        assert_eq!(sp.points.len(), 1);
        assert!(sp.meta.other_sources_excluded);
        assert!(sp
            .comparisons
            .iter()
            .all(|c| c.assessed.status == ReportStatus::InsufficientData));
    }

    #[test]
    fn stored_reports_are_capped() {
        let s = state_with_profile(GoalId::Strength, 5400);
        for _ in 0..MAX_STORED_REPORTS {
            s.db()
                .unwrap()
                .insert_report(ReportKind::Monthly, "2026-11", NOW, 1, 1, "{}")
                .unwrap();
        }
        let e = s
            .generate_monthly_report("2026-11", TODAY, 60, NOW)
            .unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Validation);
    }

    #[test]
    fn export_path_never_overwrites_an_unconfirmed_file() {
        let dir = std::env::temp_dir().join(format!("bodyos-export-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            export_path(dir.join("informe.PDF"), ExportFormat::Pdf).unwrap(),
            dir.join("informe.PDF")
        );
        assert_eq!(
            export_path(dir.join("informe"), ExportFormat::Csv).unwrap(),
            dir.join("informe.csv")
        );
        assert!(export_path(dir.join("informe.txt"), ExportFormat::Csv).is_err());
        std::fs::write(dir.join("informe.json"), b"x").unwrap();
        assert!(export_path(dir.join("informe"), ExportFormat::Json).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn one_export_at_a_time() {
        let g = ExportGuard::acquire().expect("free");
        assert!(ExportGuard::acquire().is_none());
        drop(g);
        assert!(ExportGuard::acquire().is_some());
    }
}
