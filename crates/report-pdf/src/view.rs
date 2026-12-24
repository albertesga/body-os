//! Turns a report snapshot into the data the template lays out: every text is
//! formatted here (Spanish numbers, units, states with their reliability tag), so the
//! template does no arithmetic and shows nothing that is not in the snapshot.

use body_os_domain::assessment::{DisplayUnit, ReliabilityStatistic, Side};
use body_os_domain::dashboard::muscle::{Activity, StrengthTrend, TrendReason};
use body_os_domain::dashboard::CardSource;
use body_os_domain::dashboard::TargetState;
use body_os_domain::goals::{GoalKind, GoalStatus};
use body_os_domain::report::format::{
    assessed_label, day, delta, duration, month_short, number, pct, period, unit_label, value,
};
use body_os_domain::report::status::Assessed;
use body_os_domain::report::{
    ReferenceId, Report, ReportKind, ReportSectionId, ReportSeries, ReportStatus,
};
use body_os_domain::workout::WorkoutStatus;
use serde_json::{json, Value};

use crate::svg::{body_map, chart, swatch, ChartInput};

pub(crate) struct View {
    pub data: Value,
    pub files: Vec<(String, Vec<u8>)>,
}

fn side_text(s: Side) -> &'static str {
    match s {
        Side::None => "",
        Side::Left => " · izquierdo",
        Side::Right => " · derecho",
    }
}

/// MDC95 not published as such is derived (×1,96·√2) and says from what.
fn derived_from(st: ReliabilityStatistic) -> &'static str {
    match st {
        ReliabilityStatistic::Mdc95 => "",
        ReliabilityStatistic::Sem => " derivado del SEM",
        ReliabilityStatistic::CvPercent => " derivado del CV",
        ReliabilityStatistic::TypicalError => " derivado del error típico",
        ReliabilityStatistic::Icc | ReliabilityStatistic::Mdc90 => " derivado",
    }
}

fn reference_text(r: ReferenceId, label: &str) -> String {
    match r {
        ReferenceId::PreviousMonth => format!("Mes anterior ({})", month_short(label)),
        ReferenceId::ThreeMonths => format!("Hace 3 meses ({})", month_short(label)),
        ReferenceId::TwelveMonths => format!("Hace 1 año ({})", month_short(label)),
        ReferenceId::PreviousYear => format!("Año anterior ({label})"),
        ReferenceId::StartOfYear => "Inicio del año".to_string(),
    }
}

/// Short status tag used for the table's mark column (readable without colour).
fn status_tag(a: &Assessed) -> &'static str {
    match a.status {
        ReportStatus::Improved if a.toward_target => "toward",
        ReportStatus::Worsened if a.toward_target => "away",
        ReportStatus::Improved => "improved",
        ReportStatus::Worsened => "worsened",
        ReportStatus::PossiblyNotSignificant => "nsig",
        ReportStatus::NoChange => "same",
        ReportStatus::NeutralChange => "neutral",
        ReportStatus::InsufficientData => "nodata",
    }
}

fn activity_text(a: Activity) -> &'static str {
    match a {
        Activity::Assessed => "Evaluado",
        Activity::Trained => "Entrenado",
        Activity::SelectedUntrained => "Seleccionado, no entrenado",
        Activity::Unselected => "Sin seleccionar",
    }
}

fn trend_text(t: Option<StrengthTrend>, reason: Option<TrendReason>) -> String {
    match (t, reason) {
        (Some(StrengthTrend::Improving), _) => "En mejora (1RM estimado)".into(),
        (Some(StrengthTrend::Stalled), _) => "Estancado (1RM estimado)".into(),
        (_, Some(TrendReason::NoReference)) => "Sin ejercicio de referencia".into(),
        (_, Some(TrendReason::NotExternalLoad)) => "Referencia sin carga externa".into(),
        (_, Some(TrendReason::FewSessions)) => "Sin datos suficientes (< 4 registros)".into(),
        _ => "—".into(),
    }
}

fn goal_status_text(s: GoalStatus) -> &'static str {
    match s {
        GoalStatus::Active => "Activo",
        GoalStatus::Paused => "En pausa",
        GoalStatus::Completed => "Completado",
        GoalStatus::Abandoned => "Abandonado",
    }
}

fn target_state_text(s: TargetState) -> &'static str {
    match s {
        TargetState::Reached => "Alcanzado",
        TargetState::Near => "Cerca (≥ 80 % del camino, umbral de producto)",
        TargetState::InProgress => "En curso",
        TargetState::BelowBaseline => "Más lejos que el punto de partida",
        TargetState::NoBaseline => "Sin punto de partida",
        TargetState::NoCurrent => "Sin valor actual",
    }
}

fn series_view(r: &Report, s: &ReportSeries, files: &mut Vec<(String, Vec<u8>)>) -> Value {
    let m = &s.meta;
    let wu = r.weight_unit;
    let fmt = |si: f64| value(si, m.unit, m.display_step_si, wu);
    let chart_file = chart(&ChartInput {
        points: &s.points,
        unit: m.unit,
        step_si: m.display_step_si,
        wu,
        target_si: m.target_si,
        period: (&r.period_from, &r.period_to),
    })
    .map(|svg| {
        let name = format!("/charts/{}.svg", files.len());
        files.push((name.clone(), svg.into_bytes()));
        name
    });
    let mut notes: Vec<String> = Vec::new();
    notes.push(match m.source {
        CardSource::Training => "Entrenamiento · 1RM estimado (Epley), mejor sesión del mes · línea discontinua: estimación".into(),
        CardSource::Assessment => match m.evidence_class {
            body_os_domain::assessment::EvidenceClass::Validated => "Evaluación · métrica validada".into(),
            body_os_domain::assessment::EvidenceClass::Estimate => "Evaluación · estimación".into(),
            body_os_domain::assessment::EvidenceClass::Personal => "Evaluación · métrica personal".into(),
        },
    });
    match (&m.threshold, &m.threshold_source) {
        (Some(t), src) => notes.push(format!(
            "Error de medición: MDC95 {}{}{}",
            if t.relative {
                format!("{} % del valor", number(t.mdc95, 1))
            } else {
                value(t.mdc95, m.unit, m.display_step_si, wu)
            },
            derived_from(t.statistic),
            src.as_ref()
                .map(|s| format!(" ({s}; {})", t.population))
                .unwrap_or_default()
        )),
        (None, _) => notes.push("Sin dato de fiabilidad verificado".into()),
    }
    if m.other_sources_excluded {
        notes.push("Hay resultados de otro origen o método que no se mezclan aquí".into());
    }
    if let Some(t) = m.target_si {
        notes.push(format!(
            "Objetivo {}{}",
            fmt(t),
            m.target_due
                .as_ref()
                .map(|d| format!(" para el {}", day(d)))
                .unwrap_or_default()
        ));
    }
    let comparisons: Vec<Value> = s
        .comparisons
        .iter()
        .map(|c| {
            json!({
                "reference": reference_text(c.reference, &c.label),
                "date": c.point.as_ref().map(|p| day(&p.on)).unwrap_or_else(|| "—".into()),
                "value": c.point.as_ref().map(|p| fmt(p.value)).unwrap_or_else(|| "—".into()),
                "abs": c.assessed.abs.map(|a| delta(a, m.unit, m.display_step_si, wu)).unwrap_or_else(|| "—".into()),
                "pct": c.assessed.pct.filter(|_| m.unit != DisplayUnit::Level).map(pct).unwrap_or_else(|| "—".into()),
                "status": assessed_label(&c.assessed),
                "tag": status_tag(&c.assessed),
            })
        })
        .collect();
    let monthly: Vec<Value> = s
        .monthly_values
        .iter()
        .filter_map(|mv| {
            mv.point
                .as_ref()
                .map(|p| json!({ "month": month_short(&mv.month), "value": fmt(p.value) }))
        })
        .collect();
    json!({
        "title": format!("{}{}", m.name, side_text(m.side)),
        "unit": unit_label(m.unit, wu),
        "value": s.value.as_ref().map(|v| fmt(v.value)).unwrap_or_else(|| "—".into()),
        "value_date": s.value.as_ref().map(|v| day(&v.on)).unwrap_or_default(),
        "points_in_period": s.points_in_period,
        "notes": notes,
        "chart": chart_file,
        "comparisons": comparisons,
        "trend": s.trend.as_ref().map(assessed_label),
        "trend_tag": s.trend.as_ref().map(status_tag),
        "monthly": monthly,
    })
}

pub(crate) fn build(r: &Report) -> View {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let wu = r.weight_unit;
    let monthly = r.kind == ReportKind::Monthly;
    let none_text = if monthly {
        "Sin datos en este mes."
    } else {
        "Sin datos en este año."
    };

    let t = &r.summary.training;
    let mut facts = vec![
        json!(["Entrenamientos completados", t.sessions.to_string()]),
        json!(["Tiempo registrado", duration(t.duration_s)]),
        json!(["Series de trabajo", t.working_sets.to_string()]),
    ];
    if t.cancelled > 0 {
        facts.push(json!([
            "Entrenamientos cancelados",
            t.cancelled.to_string()
        ]));
    }
    facts.push(json!([
        "Sesiones planificadas completadas",
        if r.summary.planned == 0 {
            "Sin plan".to_string()
        } else {
            format!("{} de {}", r.summary.completed_planned, r.summary.planned)
        }
    ]));
    facts.push(json!([
        "Resultados de evaluación",
        r.summary.results.to_string()
    ]));
    let within = r
        .records
        .iter()
        .filter(|x| x.assessed.status == ReportStatus::PossiblyNotSignificant)
        .count();
    facts.push(json!([
        "Marcas personales",
        if within > 0 {
            format!("{} ({within} dentro del error)", r.summary.records)
        } else {
            r.summary.records.to_string()
        }
    ]));
    facts.push(json!([
        "Objetivos completados",
        r.summary.goals_completed.to_string()
    ]));

    let groups = [
        ("improved", "Mejora observada"),
        ("toward", "Hacia tu objetivo"),
        ("nsig", "Cambio posiblemente no significativo"),
        ("same", "Sin variación"),
        ("worsened", "Deterioro observado"),
        ("away", "Lejos de tu objetivo"),
        ("neutral", "Cambio observado, sin valoración"),
        ("nodata", "Sin datos suficientes para comparar"),
    ];
    let changes: Vec<Value> = groups
        .iter()
        .filter_map(|(key, label)| {
            let items: Vec<String> = r
                .summary
                .changes
                .iter()
                .filter(|c| status_tag(&c.assessed) == *key)
                .map(|c| {
                    let tag = matches!(
                        c.assessed.status,
                        ReportStatus::Improved | ReportStatus::Worsened
                    ) && !c.assessed.reliability_known;
                    format!(
                        "{}{}",
                        c.name,
                        if tag { " (sin dato de fiabilidad)" } else { "" }
                    )
                })
                .collect();
            (!items.is_empty()).then(|| json!({ "label": label, "tag": key, "items": items }))
        })
        .collect();

    let sessions: Vec<Value> = r
        .sessions
        .iter()
        .map(|s| {
            json!([
                day(&s.on),
                format!(
                    "{}{}",
                    s.title,
                    if s.status == WorkoutStatus::Cancelled {
                        " (cancelado)"
                    } else {
                        ""
                    }
                ),
                s.duration_s.map(duration).unwrap_or_else(|| "—".into()),
                s.working_sets.to_string(),
                s.exercises.join(", "),
            ])
        })
        .collect();
    let adherence: Vec<Value> = r
        .adherence
        .iter()
        .map(|w| {
            let text = if w.no_plan {
                "Sin plan".to_string()
            } else if w.planned == 0 {
                format!("{} pendientes", w.upcoming)
            } else {
                format!(
                    "{} de {} completadas{}{}",
                    w.completed,
                    w.planned,
                    if w.skipped > 0 { format!(" · {} omitidas", w.skipped) } else { String::new() },
                    if w.upcoming > 0 { format!(" · {} pendientes", w.upcoming) } else { String::new() }
                )
            };
            json!({
                "week": format!("{} – {}", day(&w.from), day(&w.to)),
                "text": text,
                "ratio": (!w.no_plan && w.planned > 0).then(|| f64::from(w.completed) / f64::from(w.planned)),
            })
        })
        .collect();
    let months: Vec<Value> = r
        .months
        .iter()
        .map(|m| {
            json!([
                month_short(&m.month),
                m.totals.sessions.to_string(),
                duration(m.totals.duration_s),
                m.totals.working_sets.to_string(),
                if m.planned == 0 {
                    "Sin plan".to_string()
                } else {
                    format!("{} de {}", m.completed, m.planned)
                },
            ])
        })
        .collect();

    let mut sections: Vec<Value> = Vec::new();
    for sec in &r.sections {
        let subs: Vec<Value> = sec
            .subsections
            .iter()
            .map(|sub| {
                let series: Vec<Value> = sub.series.iter().map(|s| series_view(r, s, &mut files)).collect();
                json!({
                    "name": sub.name,
                    "note": (!sub.in_catalog && sub.series.is_empty()).then_some("Sin métrica en el catálogo. Puedes crear una métrica propia en Evaluación."),
                    "series": series,
                })
            })
            .collect();
        let mut v = json!({
            "id": sec.id.as_id(),
            "title": sec.title,
            "empty": if sec.has_data() { Value::Null } else { json!(none_text) },
            "subsections": subs,
        });
        if sec.id == ReportSectionId::Muscular {
            let map = body_map(&r.regions);
            files.push(("/map.svg".into(), map.into_bytes()));
            for a in [
                Activity::Assessed,
                Activity::Trained,
                Activity::SelectedUntrained,
                Activity::Unselected,
            ] {
                files.push((format!("/legend-{}.svg", a.as_id()), swatch(a).into_bytes()));
            }
            v["map"] = json!("/map.svg");
            v["legend"] = json!([
                ["/legend-assessed.svg", "Evaluado"],
                ["/legend-trained.svg", "Entrenado"],
                [
                    "/legend-selected-untrained.svg",
                    "Seleccionado, no entrenado"
                ],
                ["/legend-unselected.svg", "Sin seleccionar"],
            ]);
            v["muscles"] = json!(r
                .muscles
                .iter()
                .map(|m| json!([
                    m.name,
                    m.direct_sets.to_string(),
                    m.indirect_sets.to_string(),
                    activity_text(m.activity),
                    trend_text(m.trend, m.trend_reason),
                ]))
                .collect::<Vec<_>>());
            if !r.muscles.is_empty() {
                v["empty"] = Value::Null;
            }
        }
        sections.push(v);
    }

    let goals: Vec<Value> = r
        .goals
        .iter()
        .map(|g| {
            let fmt = |si: f64| match (g.display_unit, g.display_step_si) {
                (Some(u), Some(step)) => value(si, u, step, wu),
                (Some(u), None) => value(si, u, 0.0, wu),
                _ => number(si, 0),
            };
            let progress = match g.kind {
                GoalKind::Skill => match (g.stages_reached, g.stages_total) {
                    (Some(a), Some(b)) => format!("{a} de {b} etapas"),
                    _ => "—".into(),
                },
                _ => match (g.start_si, g.current_si, g.target_si) {
                    (s, Some(c), Some(t)) => format!(
                        "{}{} → objetivo {}",
                        s.map(|s| format!("{} → ", fmt(s))).unwrap_or_default(),
                        fmt(c),
                        fmt(t)
                    ),
                    (_, None, Some(t)) => format!("Sin valor actual · objetivo {}", fmt(t)),
                    _ => "—".into(),
                },
            };
            let mut detail: Vec<String> = Vec::new();
            if g.completed_in_period {
                if let Some(c) = &g.completed_at {
                    detail.push(format!("Completado el {}", day(c)));
                }
            }
            if g.attempts_in_period > 0 {
                detail.push(format!(
                    "{} intentos en el periodo ({} con éxito)",
                    g.attempts_in_period, g.successful_attempts_in_period
                ));
            }
            if !g.stages_reached_in_period.is_empty() {
                detail.push(format!("Etapas alcanzadas: {}", g.stages_reached_in_period.join(", ")));
            }
            if let Some(d) = &g.due_date {
                detail.push(format!("Fecha objetivo: {}", day(d)));
            }
            json!({
                "title": g.title,
                "status": goal_status_text(g.status),
                "state": if g.kind == GoalKind::Skill { Value::Null } else { json!(target_state_text(g.state)) },
                "progress": progress,
                "pct": g.progress_pct,
                "detail": detail.join(" · "),
            })
        })
        .collect();

    let records: Vec<Value> = r
        .records
        .iter()
        .map(|x| {
            json!([
                format!(
                    "{}{}{}",
                    x.name,
                    side_text(x.side),
                    if x.source == CardSource::Training {
                        " · 1RM estimado"
                    } else {
                        ""
                    }
                ),
                format!(
                    "{} ({})",
                    value(x.value.value, x.unit, x.display_step_si, wu),
                    day(&x.value.on)
                ),
                format!(
                    "{} ({})",
                    value(x.previous_best.value, x.unit, x.display_step_si, wu),
                    day(&x.previous_best.on)
                ),
                assessed_label(&x.assessed),
            ])
        })
        .collect();

    let mut missing: Vec<Value> = Vec::new();
    for sec in body_os_domain::report::sections::METRIC_SECTIONS {
        let items: Vec<String> = r
            .missing
            .iter()
            .filter(|m| m.section == sec)
            .map(|m| match (&m.metric_id, &m.last_on) {
                (None, _) => format!("{} (sin métrica en el catálogo)", m.name),
                (Some(_), Some(d)) => {
                    format!("{}{} · último: {}", m.name, side_text(m.side), day(d))
                }
                (Some(_), None) => format!("{}{} · nunca medido", m.name, side_text(m.side)),
            })
            .collect();
        if !items.is_empty() {
            missing.push(json!({ "section": sec.title(), "items": items }));
        }
    }

    let priorities: Vec<Value> = r
        .priorities
        .iter()
        .map(|p| {
            json!({
                "subject": p.subject,
                "rule": p.rule.text(),
                "date": p.date.as_ref().map(|d| day(d)),
                "detail": p.detail,
            })
        })
        .collect();

    let kind_text = if monthly {
        "Informe mensual"
    } else {
        "Informe anual"
    };
    let partial = r.data_until != r.period_to;
    let data = json!({
        "kind": kind_text,
        "monthly": monthly,
        "period": period(&r.period),
        "period_range": format!("{} – {}", day(&r.period_from), day(&r.period_to)),
        "generated": format!("{} {} UTC", day(&r.generated_at), r.generated_at.get(11..16).unwrap_or("")),
        "data_until": day(&r.data_until),
        "partial": partial,
        "metric_version": r.metric_version,
        "format_version": r.format_version,
        "weight_unit": wu.as_id(),
        "sources": r.sources.len(),
        "facts": facts,
        "changes": changes,
        "sessions": sessions,
        "adherence": adherence,
        "months": months,
        "sections": sections,
        "goals": goals,
        "records": records,
        "missing": missing,
        "priorities": priorities,
        "none_text": none_text,
        "compare_text": if monthly {
            "Cada serie se compara con su valor del mes anterior, de hace 3 meses y de hace un año. Valor del mes: último resultado válido (evaluación) o mejor 1RM estimado de sesión (entrenamiento)."
        } else {
            "Cada serie se compara con el último valor del año anterior y con su primer valor del año. La comparación del inicio con el final del año necesita al menos 3 medidas en el año; no es una regresión."
        },
    });
    View { data, files }
}
