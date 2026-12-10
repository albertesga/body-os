//! Simulated snapshots for the renderer's tests and the evidence screenshots. They are
//! built with the same domain functions the app uses; the values are made up.

use body_os_domain::assessment::compare::Threshold;
use body_os_domain::assessment::{
    Direction, DisplayUnit, EvidenceClass, ReliabilityStatistic, Side,
};
use body_os_domain::calendar::{EntryKind, EntryStatus};
use body_os_domain::civil_date::CivilDate;
use body_os_domain::dashboard::dimensions::DimensionId;
use body_os_domain::dashboard::muscle::{Activity, RegionStatus, StrengthTrend};
use body_os_domain::dashboard::{CardSource, TargetState};
use body_os_domain::goals::{GoalKind, GoalPriority, GoalStatus};
use body_os_domain::report::priorities::{priorities, DueItem, PriorityInput};
use body_os_domain::report::sections::METRIC_SECTIONS;
use body_os_domain::report::{
    build_annual, build_monthly, record, weekly_adherence, GoalRow, MetricSection, MissingRow,
    Month, MonthTraining, MuscleRow, PlannedEntry, Report, ReportKind, ReportPoint,
    ReportSectionId, ReportSeries, ReportSummary, SeriesInput, SeriesMeta, SessionRow, Subsection,
    SummaryEntry, TrainingTotals, ValueRule, FORMAT_VERSION, METRIC_VERSION,
};
use body_os_domain::units::WeightUnit;
use body_os_domain::workout::WorkoutStatus;

fn p(on: &str, v: f64, est: bool) -> ReportPoint {
    ReportPoint {
        on: on.into(),
        at: format!("{on}T08:00:00Z"),
        value: v,
        estimated: est,
        record: format!("assessment_measurement:{on}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn meta(
    key: &str,
    name: &str,
    section: ReportSectionId,
    sub: (&str, &str),
    unit: DisplayUnit,
    dir: Direction,
    step: f64,
    side: Side,
) -> SeriesMeta {
    SeriesMeta {
        key: key.into(),
        source: CardSource::Assessment,
        ref_id: key.into(),
        side,
        name: name.into(),
        section,
        subdimension: sub.0.into(),
        subdimension_name: sub.1.into(),
        unit,
        direction: dir,
        evidence_class: EvidenceClass::Personal,
        value_rule: ValueRule::Latest,
        display_step_si: step,
        threshold: None,
        threshold_source: None,
        target_si: None,
        target_due: None,
        other_sources_excluded: false,
    }
}

fn inputs() -> Vec<SeriesInput> {
    let mut cmj = meta(
        "assessment:countermovement-jump:none",
        "Salto con contramovimiento (CMJ)",
        ReportSectionId::Power,
        ("power", "Potencia"),
        DisplayUnit::Cm,
        Direction::HigherBetter,
        0.001,
        Side::None,
    );
    cmj.evidence_class = EvidenceClass::Validated;
    cmj.threshold = Some(Threshold {
        statistic: ReliabilityStatistic::CvPercent,
        datum: 3.5,
        mdc95: 3.5 * 1.96 * std::f64::consts::SQRT_2,
        relative: true,
        population: "simulada".into(),
        source_id: "sample".into(),
    });
    // Simulated test threshold: not a published value.
    cmj.threshold_source = Some("fuente simulada, datos de prueba".into());
    let mut bench = meta(
        "training:barbell-bench-press",
        "Press de banca con barra",
        ReportSectionId::Strength,
        ("training-e1rm", "1RM estimado en entrenamiento"),
        DisplayUnit::Kg,
        Direction::HigherBetter,
        2.5,
        Side::None,
    );
    bench.source = CardSource::Training;
    bench.value_rule = ValueRule::BestOfMonth;
    bench.evidence_class = EvidenceClass::Estimate;
    bench.target_si = Some(100.0);
    bench.target_due = Some("2027-03-01".into());
    let e = |on: &str, v: f64| ReportPoint {
        record: format!("workout_e1rm:{on}:barbell-bench-press"),
        ..p(on, v, true)
    };
    vec![
        SeriesInput {
            meta: meta(
                "assessment:body-mass:none",
                "Peso corporal",
                ReportSectionId::BodyComposition,
                ("weight", "Peso"),
                DisplayUnit::Kg,
                Direction::Neutral,
                0.1,
                Side::None,
            ),
            points: vec![
                p("2025-11-20", 76.0, false),
                p("2026-03-02", 75.6, false),
                p("2026-08-15", 75.1, false),
                p("2026-10-12", 74.8, false),
                p("2026-11-03", 74.9, false),
                p("2026-11-28", 74.2, false),
            ],
            target: None,
        },
        SeriesInput {
            meta: cmj,
            points: vec![
                p("2026-05-10", 0.372, false),
                p("2026-08-10", 0.381, false),
                p("2026-10-09", 0.384, false),
                p("2026-11-14", 0.391, false),
            ],
            target: None,
        },
        SeriesInput {
            meta: meta(
                "assessment:sprint-10m:none",
                "Sprint 10 m",
                ReportSectionId::Speed,
                ("sprint", "Sprint"),
                DisplayUnit::S,
                Direction::LowerBetter,
                0.01,
                Side::None,
            ),
            points: vec![p("2026-10-09", 1.88, false), p("2026-11-14", 1.93, false)],
            target: None,
        },
        SeriesInput {
            meta: meta(
                "assessment:grip-strength:left",
                "Dinamometría de prensión manual",
                ReportSectionId::Strength,
                ("strength", "Fuerza"),
                DisplayUnit::Kg,
                Direction::HigherBetter,
                0.1,
                Side::Left,
            ),
            points: vec![p("2026-08-02", 44.0, false), p("2026-11-25", 46.0, false)],
            target: None,
        },
        SeriesInput {
            meta: meta(
                "assessment:knee-to-wall:right",
                "Rodilla a la pared",
                ReportSectionId::Mobility,
                ("ankle", "Tobillo"),
                DisplayUnit::Cm,
                Direction::HigherBetter,
                0.001,
                Side::Right,
            ),
            points: vec![p("2026-10-20", 0.112, false), p("2026-11-20", 0.112, false)],
            target: None,
        },
        SeriesInput {
            meta: bench,
            points: vec![
                e("2025-11-12", 85.0),
                e("2026-08-05", 90.0),
                e("2026-10-07", 92.5),
                e("2026-10-21", 95.0),
                e("2026-11-04", 95.0),
                e("2026-11-11", 97.5),
                e("2026-11-25", 97.5),
            ],
            target: None,
        },
    ]
}

fn sections(series: &[(ReportSeries, Vec<ReportPoint>)]) -> Vec<MetricSection> {
    METRIC_SECTIONS
        .iter()
        .map(|sec| {
            let mut subs: Vec<Subsection> = Vec::new();
            for (s, _) in series.iter().filter(|(s, _)| s.meta.section == *sec) {
                match subs.iter_mut().find(|x| x.id == s.meta.subdimension) {
                    Some(x) => x.series.push(s.clone()),
                    None => subs.push(Subsection {
                        id: s.meta.subdimension.clone(),
                        name: s.meta.subdimension_name.clone(),
                        in_catalog: true,
                        series: vec![s.clone()],
                    }),
                }
            }
            if *sec == ReportSectionId::Balance {
                subs.push(Subsection {
                    id: "balance".into(),
                    name: "Equilibrio".into(),
                    in_catalog: false,
                    series: vec![],
                });
            }
            MetricSection {
                id: *sec,
                title: sec.title().into(),
                subsections: subs,
            }
        })
        .collect()
}

fn regions() -> Vec<RegionStatus> {
    let r = |id: &str, m: &str, a: Activity, t: Option<StrengthTrend>| RegionStatus {
        region_id: id.into(),
        muscle_id: m.into(),
        activity: a,
        trend: t,
        trend_reason: None,
        reference_exercise_id: None,
        sessions: 4,
    };
    vec![
        r(
            "pectoralis-major-sternocostal",
            "pectoralis-major",
            Activity::Trained,
            Some(StrengthTrend::Improving),
        ),
        r(
            "pectoralis-major-clavicular",
            "pectoralis-major",
            Activity::Trained,
            Some(StrengthTrend::Improving),
        ),
        r(
            "quadriceps",
            "quadriceps",
            Activity::Assessed,
            Some(StrengthTrend::Stalled),
        ),
        r(
            "gluteus-maximus",
            "gluteus-maximus",
            Activity::Trained,
            None,
        ),
        r(
            "latissimus-dorsi",
            "latissimus-dorsi",
            Activity::SelectedUntrained,
            None,
        ),
        r(
            "deltoid-anterior",
            "deltoid-anterior",
            Activity::Trained,
            None,
        ),
    ]
}

fn base(kind: ReportKind, period: &str, from: &str, to: &str, until: &str) -> Report {
    Report {
        format_version: FORMAT_VERSION,
        metric_version: METRIC_VERSION,
        kind,
        period: period.into(),
        period_from: from.into(),
        period_to: to.into(),
        data_until: until.into(),
        generated_at: "2026-12-01T09:30:00Z".into(),
        utc_offset_min: 60,
        weight_unit: WeightUnit::Kg,
        summary: ReportSummary {
            training: TrainingTotals::default(),
            planned: 0,
            completed_planned: 0,
            results: 0,
            goals_completed: 0,
            records: 0,
            changes: vec![],
        },
        sessions: vec![],
        adherence: vec![],
        months: vec![],
        sections: vec![],
        muscles: vec![],
        regions: vec![],
        goals: vec![],
        records: vec![],
        missing: vec![],
        priorities: vec![],
        sources: vec![],
    }
}

fn sessions(month: &str, n: u32) -> Vec<SessionRow> {
    (0..n)
        .map(|i| {
            let on = format!("{month}-{:02}", 2 + i * 3);
            SessionRow {
                session_id: i + 1,
                on: on.clone(),
                started_at: format!("{on}T17:00:00Z"),
                title: if i % 2 == 0 {
                    "Rutina A · torso".into()
                } else {
                    "Rutina B · pierna".into()
                },
                status: if i == n - 1 {
                    WorkoutStatus::Cancelled
                } else {
                    WorkoutStatus::Completed
                },
                duration_s: Some(3600 + i * 120),
                working_sets: 14 + i % 3,
                exercises: if i % 2 == 0 {
                    vec![
                        "Press de banca con barra".into(),
                        "Remo con barra".into(),
                        "Press militar".into(),
                    ]
                } else {
                    vec![
                        "Sentadilla trasera".into(),
                        "Peso muerto rumano".into(),
                        "Hip thrust".into(),
                    ]
                },
                record: format!("workout_session:{}", i + 1),
            }
        })
        .collect()
}

fn goals() -> Vec<GoalRow> {
    vec![
        GoalRow {
            goal_id: 1,
            title: "Press de banca 100 kg".into(),
            kind: GoalKind::Performance,
            priority: GoalPriority::High,
            status: GoalStatus::Active,
            state: TargetState::Near,
            progress_pct: Some(83),
            display_unit: Some(DisplayUnit::Kg),
            display_step_si: Some(2.5),
            start_si: Some(85.0),
            current_si: Some(97.5),
            target_si: Some(100.0),
            stages_reached: None,
            stages_total: None,
            due_date: Some("2026-12-20".into()),
            created_at: "2026-06-01T10:00:00Z".into(),
            completed_at: None,
            completed_in_period: false,
            attempts_in_period: 0,
            successful_attempts_in_period: 0,
            stages_reached_in_period: vec![],
            record: "goal:1".into(),
        },
        GoalRow {
            goal_id: 2,
            title: "Dominada estricta".into(),
            kind: GoalKind::Skill,
            priority: GoalPriority::Medium,
            status: GoalStatus::Completed,
            state: TargetState::Reached,
            progress_pct: Some(100),
            display_unit: None,
            display_step_si: None,
            start_si: None,
            current_si: None,
            target_si: None,
            stages_reached: Some(5),
            stages_total: Some(5),
            due_date: None,
            created_at: "2026-03-01T10:00:00Z".into(),
            completed_at: Some("2026-11-20T18:00:00Z".into()),
            completed_in_period: true,
            attempts_in_period: 6,
            successful_attempts_in_period: 3,
            stages_reached_in_period: vec!["Dominada estricta".into()],
            record: "goal:2".into(),
        },
    ]
}

pub(crate) fn monthly() -> Report {
    let month = Month::parse("2026-11").unwrap();
    let built: Vec<(ReportSeries, Vec<ReportPoint>)> = inputs()
        .into_iter()
        .filter_map(|i| {
            let pts = i.points.clone();
            build_monthly(i, month).map(|s| (s, pts))
        })
        .collect();
    let mut r = base(
        ReportKind::Monthly,
        "2026-11",
        "2026-11-01",
        "2026-11-30",
        "2026-11-30",
    );
    r.sections = sections(&built);
    r.records = built
        .iter()
        .filter_map(|(s, h)| record(s, h, "2026-11-01"))
        .collect();
    r.sessions = sessions("2026-11", 9);
    let entries: Vec<PlannedEntry> = (0..10)
        .map(|i| PlannedEntry {
            date: CivilDate::parse("2026-11-02").unwrap().add_days(i * 3),
            kind: EntryKind::Strength,
            status: if i == 4 {
                EntryStatus::Skipped
            } else if i < 9 {
                EntryStatus::Completed
            } else {
                EntryStatus::Pending
            },
        })
        .collect();
    r.adherence = weekly_adherence(
        &entries,
        month.span(),
        CivilDate::parse("2026-11-30").unwrap(),
    );
    r.regions = regions();
    r.muscles = muscles();
    r.goals = goals();
    r.missing = vec![
        MissingRow {
            section: ReportSectionId::Cardio,
            dimension: DimensionId::Cardiorespiratory,
            subdimension_name: "VO2max".into(),
            metric_id: Some("vo2max-wearable".into()),
            name: "VO2max (reloj)".into(),
            side: Side::None,
            last_on: Some("2026-08-01".into()),
        },
        MissingRow {
            section: ReportSectionId::Balance,
            dimension: DimensionId::MobilityBalance,
            subdimension_name: "Equilibrio".into(),
            metric_id: None,
            name: "Equilibrio".into(),
            side: Side::None,
            last_on: None,
        },
    ];
    let changes: Vec<SummaryEntry> = built
        .iter()
        .map(|(s, _)| SummaryEntry {
            series_key: s.meta.key.clone(),
            name: s.meta.name.clone(),
            section: s.meta.section,
            assessed: s.comparisons[0].assessed.clone(),
        })
        .collect();
    r.priorities = priorities(&PriorityInput {
        data_until: CivilDate::parse("2026-11-30").unwrap(),
        goals_due: &[DueItem {
            subject: "Press de banca 100 kg".into(),
            due: "2026-12-20".into(),
            reference: "goal:1".into(),
        }],
        targets_due: &[],
        changes: &changes,
        last_measure: &METRIC_SECTIONS.map(|s| {
            (
                s,
                (s != ReportSectionId::Cardio && s != ReportSectionId::Balance)
                    .then(|| "2026-11-20".to_string()),
            )
        }),
        weeks: &r.adherence,
    });
    r.summary = ReportSummary {
        training: TrainingTotals::of(&r.sessions),
        planned: r.adherence.iter().map(|w| w.planned).sum(),
        completed_planned: r.adherence.iter().map(|w| w.completed).sum(),
        results: 7,
        goals_completed: 1,
        records: r.records.len() as u32,
        changes,
    };
    r
}

pub(crate) fn empty() -> Report {
    let mut r = base(
        ReportKind::Monthly,
        "2026-12",
        "2026-12-01",
        "2026-12-31",
        "2026-12-10",
    );
    r.sections = sections(&[]);
    let month = Month::parse("2026-12").unwrap();
    r.adherence = weekly_adherence(&[], month.span(), CivilDate::parse("2026-12-10").unwrap());
    r.priorities = priorities(&PriorityInput {
        data_until: CivilDate::parse("2026-12-10").unwrap(),
        goals_due: &[],
        targets_due: &[],
        changes: &[],
        last_measure: &[],
        weeks: &r.adherence,
    });
    r
}

pub(crate) fn annual() -> Report {
    let built: Vec<(ReportSeries, Vec<ReportPoint>)> = inputs()
        .into_iter()
        .filter_map(|i| {
            let pts = i.points.clone();
            build_annual(i, 2026).map(|s| (s, pts))
        })
        .collect();
    let mut r = base(
        ReportKind::Annual,
        "2026",
        "2026-01-01",
        "2026-12-31",
        "2026-12-10",
    );
    r.sections = sections(&built);
    r.records = built
        .iter()
        .filter_map(|(s, h)| record(s, h, "2026-01-01"))
        .collect();
    r.months = (1..=12)
        .map(|m| {
            let rows = if m <= 11 {
                sessions(&format!("2026-{m:02}"), 8 + m % 3)
            } else {
                vec![]
            };
            MonthTraining {
                month: format!("2026-{m:02}"),
                totals: TrainingTotals::of(&rows),
                planned: if m <= 11 { 10 } else { 0 },
                completed: if m <= 11 { 7 + m % 3 } else { 0 },
            }
        })
        .collect();
    r.regions = regions();
    r.muscles = muscles();
    r.goals = goals();
    r.summary = ReportSummary {
        training: TrainingTotals {
            sessions: r.months.iter().map(|m| m.totals.sessions).sum(),
            cancelled: r.months.iter().map(|m| m.totals.cancelled).sum(),
            duration_s: r.months.iter().map(|m| m.totals.duration_s).sum(),
            working_sets: r.months.iter().map(|m| m.totals.working_sets).sum(),
        },
        planned: 110,
        completed_planned: 88,
        results: 40,
        goals_completed: 1,
        records: r.records.len() as u32,
        changes: built
            .iter()
            .map(|(s, _)| SummaryEntry {
                series_key: s.meta.key.clone(),
                name: s.meta.name.clone(),
                section: s.meta.section,
                assessed: s.comparisons[0].assessed.clone(),
            })
            .collect(),
    };
    r
}

fn muscles() -> Vec<MuscleRow> {
    vec![
        MuscleRow {
            region_id: "pectoralis-major-sternocostal".into(),
            muscle_id: "pectoralis-major".into(),
            name: "Pectoral mayor (esternocostal)".into(),
            direct_sets: 24,
            indirect_sets: 6,
            activity: Activity::Trained,
            trend: Some(StrengthTrend::Improving),
            trend_reason: None,
            reference_exercise_id: Some("barbell-bench-press".into()),
            reference_sessions: 4,
        },
        MuscleRow {
            region_id: "quadriceps".into(),
            muscle_id: "quadriceps".into(),
            name: "Cuádriceps".into(),
            direct_sets: 20,
            indirect_sets: 0,
            activity: Activity::Assessed,
            trend: Some(StrengthTrend::Stalled),
            trend_reason: None,
            reference_exercise_id: Some("back-squat".into()),
            reference_sessions: 4,
        },
    ]
}
