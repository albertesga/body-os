//! Focus sessions: pure rules for planning stages, deriving time from events, the recommended
//! daily plan and the session summary. Every number here is a product convention (configurable),
//! not an evidence-based value. Time spent and demonstrated learning are kept separate.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::historical_date::days_from_civil;
use super::methodology::Interaction;
use crate::error::Issue;

/// Allowed session length in whole minutes.
pub const MIN_MINUTES: u32 = 5;
pub const MAX_MINUTES: u32 = 240;
pub const PRESET_MINUTES: [u32; 4] = [15, 25, 45, 60];
/// Convention: an open session whose last event is older than this is treated as interrupted.
pub const RECOVERY_IDLE_SECONDS: i64 = 300;
/// Convention: cards frozen in a session's scope.
pub const MAX_SCOPE_ITEMS: usize = 500;
pub const OBJECTIVE_MAX: usize = 500;
pub const NOTES_MAX: usize = 20_000;
pub const REFLECTION_MAX: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "FocusOrigin")]
pub enum Origin {
    Domain,
    Topic,
    Card,
    ReviewQueue,
    Objective,
    DailyPlan,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::Topic => "topic",
            Self::Card => "card",
            Self::ReviewQueue => "review_queue",
            Self::Objective => "objective",
            Self::DailyPlan => "daily_plan",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "domain" => Self::Domain,
            "topic" => Self::Topic,
            "card" => Self::Card,
            "review_queue" => Self::ReviewQueue,
            "objective" => Self::Objective,
            "daily_plan" => Self::DailyPlan,
            _ => return None,
        })
    }
}

/// A stage of the registry (`focus_stage`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusStageDef")]
pub struct StageDef {
    pub key: String,
    pub label: String,
    pub description: String,
    pub weight: u32,
    pub offers_methods: bool,
}

pub const RETRIEVAL_STAGES: [&str; 2] = ["warm_up", "retrieval"];

/// Interactions that count as retrieval (reviews) rather than tasks.
pub fn is_retrieval(i: Interaction) -> bool {
    matches!(
        i,
        Interaction::Recall | Interaction::Cloze | Interaction::Choice | Interaction::Ordering
    )
}

/// Problems of the stage registry: unknown stages in the map, methods in stages without methods,
/// non-retrieval methods in warm-up/retrieval.
pub fn stage_map_problems(
    stages: &[StageDef],
    map: &[(String, String)],
    interaction_of: impl Fn(&str) -> Option<Interaction>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (stage, method) in map {
        let Some(def) = stages.iter().find(|s| &s.key == stage) else {
            out.push(format!("etapa desconocida «{stage}»"));
            continue;
        };
        if !def.offers_methods {
            out.push(format!("la etapa «{stage}» no admite métodos"));
        }
        match interaction_of(method) {
            None => out.push(format!("método desconocido «{method}»")),
            Some(i) if RETRIEVAL_STAGES.contains(&stage.as_str()) && !is_retrieval(i) => out.push(
                format!("«{method}» no es de recuperación y no puede ir en «{stage}»"),
            ),
            _ => {}
        }
    }
    out
}

pub fn validate_minutes(minutes: u32) -> Result<(), Issue> {
    if (MIN_MINUTES..=MAX_MINUTES).contains(&minutes) {
        Ok(())
    } else {
        Err(Issue::new(
            "plannedMinutes",
            format!("La duración debe estar entre {MIN_MINUTES} y {MAX_MINUTES} minutos"),
        ))
    }
}

/// Splits `total` minutes by `weights` (largest remainder), at least 1 minute each, exact sum.
/// Returns None if there are more stages than minutes.
pub fn allocate_minutes(total: u32, weights: &[u32]) -> Option<Vec<u32>> {
    let n = weights.len() as u32;
    if n == 0 || total < n {
        return None;
    }
    // Everyone gets 1; the rest is split proportionally.
    let rest = u64::from(total - n);
    let wsum: u64 = weights.iter().map(|w| u64::from((*w).max(1))).sum();
    let mut out: Vec<u32> = Vec::with_capacity(weights.len());
    let mut rems: Vec<(u64, usize)> = Vec::new();
    let mut used = 0u64;
    for (i, w) in weights.iter().enumerate() {
        let num = rest * u64::from((*w).max(1));
        let q = num / wsum;
        used += q;
        out.push(1 + q as u32);
        rems.push((num % wsum, i));
    }
    // Largest remainders first; ties go to the earlier stage.
    rems.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, i) in rems.into_iter().take((rest - used) as usize) {
        out[i] += 1;
    }
    Some(out)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusStageRequest")]
pub struct StageRequest {
    pub stage: String,
    #[serde(default)]
    pub method_key: Option<String>,
    #[serde(default)]
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusPlannedStage")]
pub struct PlannedStage {
    pub position: u32,
    pub stage: String,
    pub method_key: Option<String>,
    pub minutes: u32,
}

/// Validates the chosen stages and assigns minutes. `offered(stage)` lists the methods the
/// domain may use in that stage (first = default). Minutes given by the user are kept; the rest
/// of the session is split among the others by weight. If every stage has minutes, they must
/// add up to the session length.
pub fn plan_stages(
    total: u32,
    requests: &[StageRequest],
    stages: &[StageDef],
    offered: impl Fn(&str) -> Vec<String>,
) -> Result<Vec<PlannedStage>, Vec<Issue>> {
    let mut issues = Vec::new();
    if let Err(i) = validate_minutes(total) {
        issues.push(i);
    }
    if requests.is_empty() {
        issues.push(Issue::new("stages", "Elige al menos una parte"));
        return Err(issues);
    }
    let mut last_order: Option<usize> = None;
    let mut defs: Vec<&StageDef> = Vec::new();
    let mut methods: Vec<Option<String>> = Vec::new();
    for (i, r) in requests.iter().enumerate() {
        let path = format!("stages.{i}");
        let Some(order) = stages.iter().position(|s| s.key == r.stage) else {
            issues.push(Issue::new(path, "Parte desconocida"));
            continue;
        };
        if last_order.is_some_and(|l| order <= l) {
            issues.push(Issue::new(
                path.clone(),
                "Las partes van en orden y sin repetirse",
            ));
        }
        last_order = Some(order);
        let def = &stages[order];
        defs.push(def);
        let allowed = offered(&def.key);
        let method = if def.offers_methods {
            match &r.method_key {
                Some(m) if allowed.contains(m) => Some(m.clone()),
                Some(_) => {
                    issues.push(Issue::new(
                        format!("{path}.methodKey"),
                        format!("Ese método no está disponible en «{}»", def.label),
                    ));
                    None
                }
                None => match allowed.first() {
                    Some(m) => Some(m.clone()),
                    None => {
                        issues.push(Issue::new(
                            format!("{path}.methodKey"),
                            format!("No hay métodos para «{}» en este dominio", def.label),
                        ));
                        None
                    }
                },
            }
        } else {
            if r.method_key.is_some() {
                issues.push(Issue::new(
                    format!("{path}.methodKey"),
                    format!("«{}» no usa métodos", def.label),
                ));
            }
            None
        };
        methods.push(method);
        if r.minutes == Some(0) {
            issues.push(Issue::new(
                format!("{path}.minutes"),
                "Cada parte necesita al menos 1 minuto",
            ));
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let fixed: u32 = requests.iter().filter_map(|r| r.minutes).sum();
    let free: Vec<usize> = (0..requests.len())
        .filter(|i| requests[*i].minutes.is_none())
        .collect();
    let mut minutes: Vec<u32> = requests.iter().map(|r| r.minutes.unwrap_or(0)).collect();
    if free.is_empty() {
        if fixed != total {
            return Err(vec![Issue::new(
                "stages",
                format!("Los minutos de las partes suman {fixed} y la sesión dura {total}"),
            )]);
        }
    } else {
        let weights: Vec<u32> = free.iter().map(|i| defs[*i].weight).collect();
        let Some(split) = total
            .checked_sub(fixed)
            .and_then(|left| allocate_minutes(left, &weights))
        else {
            return Err(vec![Issue::new(
                "stages",
                "No quedan minutos suficientes para el resto de partes",
            )]);
        };
        for (i, m) in free.iter().zip(split) {
            minutes[*i] = m;
        }
    }
    Ok(requests
        .iter()
        .enumerate()
        .map(|(i, _)| PlannedStage {
            position: i as u32,
            stage: defs[i].key.clone(),
            method_key: methods[i].clone(),
            minutes: minutes[i],
        })
        .collect())
}

/// Seconds since the Unix epoch of an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SS…`).
pub fn iso_seconds(s: &str) -> Option<i64> {
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let mo: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    let h: i64 = s.get(11..13)?.parse().ok()?;
    let mi: i64 = s.get(14..16)?.parse().ok()?;
    let se: i64 = s.get(17..19)?.parse().ok()?;
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "SessionEventKind")]
pub enum EventKind {
    Start,
    Pause,
    Resume,
    AutoPause,
    StageStart,
    StageComplete,
    StageSkip,
    Complete,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::AutoPause => "auto_pause",
            Self::StageStart => "stage_start",
            Self::StageComplete => "stage_complete",
            Self::StageSkip => "stage_skip",
            Self::Complete => "complete",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "start" => Self::Start,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "auto_pause" => Self::AutoPause,
            "stage_start" => Self::StageStart,
            "stage_complete" => Self::StageComplete,
            "stage_skip" => Self::StageSkip,
            "complete" => Self::Complete,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: EventKind,
    pub position: Option<u32>,
    /// Unix seconds.
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "FocusStageState")]
pub enum StageState {
    Pending,
    Current,
    Done,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    /// Time spent, excluding pauses.
    pub active_seconds: i64,
    /// The clock is running (not paused nor completed).
    pub running: bool,
    pub stage_states: Vec<StageState>,
    /// Active seconds spent while each stage was current.
    pub stage_seconds: Vec<i64>,
    pub current: Option<u32>,
    pub last_event_at: Option<i64>,
}

/// Derives the session clock and stage progress from its events (in insertion order).
pub fn timeline(events: &[Event], stage_count: usize, now: i64) -> Timeline {
    let mut t = Timeline {
        active_seconds: 0,
        running: false,
        stage_states: vec![StageState::Pending; stage_count],
        stage_seconds: vec![0; stage_count],
        current: None,
        last_event_at: None,
    };
    // Running time is attributed to the stage that was current during it.
    let mut since: Option<i64> = None;
    let close = |t: &mut Timeline, since: &mut Option<i64>, until: i64| {
        if let Some(s) = *since {
            let d = (until - s).max(0);
            t.active_seconds += d;
            if let Some(c) = t.current {
                if let Some(x) = t.stage_seconds.get_mut(c as usize) {
                    *x += d;
                }
            }
            *since = Some(until);
        }
    };
    for e in events {
        t.last_event_at = Some(e.at);
        match e.kind {
            EventKind::Start | EventKind::Resume => {
                if since.is_none() {
                    since = Some(e.at);
                }
            }
            EventKind::Pause | EventKind::AutoPause | EventKind::Complete => {
                close(&mut t, &mut since, e.at);
                since = None;
            }
            EventKind::StageStart | EventKind::StageComplete | EventKind::StageSkip => {
                close(&mut t, &mut since, e.at);
                let Some(p) = e.position.filter(|p| (*p as usize) < stage_count) else {
                    continue;
                };
                match e.kind {
                    EventKind::StageStart => {
                        if let Some(c) = t.current {
                            if t.stage_states[c as usize] == StageState::Current {
                                t.stage_states[c as usize] = StageState::Pending;
                            }
                        }
                        t.stage_states[p as usize] = StageState::Current;
                        t.current = Some(p);
                    }
                    EventKind::StageComplete => {
                        t.stage_states[p as usize] = StageState::Done;
                        if t.current == Some(p) {
                            t.current = None;
                        }
                    }
                    _ => {
                        t.stage_states[p as usize] = StageState::Skipped;
                        if t.current == Some(p) {
                            t.current = None;
                        }
                    }
                }
            }
        }
    }
    t.running = since.is_some();
    let end = now.max(t.last_event_at.unwrap_or(now));
    close(&mut t, &mut since, end);
    t
}

/// Convention for an interrupted session (the app was closed or the computer slept while it
/// ran): if the clock is running and there was no activity (session event or saved attempt,
/// `last_activity`) for `RECOVERY_IDLE_SECONDS`, the session is paused at
/// `min(now, last activity + planned minutes left at that moment)`. Returns that time.
pub fn recovery_pause_at(
    events: &[Event],
    stage_count: usize,
    planned_minutes: u32,
    last_activity: Option<i64>,
    now: i64,
) -> Option<i64> {
    let at_now = timeline(events, stage_count, now);
    if !at_now.running {
        return None;
    }
    let last = at_now.last_event_at?.max(last_activity.unwrap_or(i64::MIN));
    if now - last <= RECOVERY_IDLE_SECONDS {
        return None;
    }
    let at_last = timeline(events, stage_count, last);
    let left = (i64::from(planned_minutes) * 60 - at_last.active_seconds).max(0);
    Some(now.min(last + left))
}

/// Which transition is being requested.
pub fn check_transition(
    status: &str,
    t: &Timeline,
    kind: EventKind,
    position: Option<u32>,
    stage_count: usize,
) -> Result<(), String> {
    let open = status == "active" || status == "paused";
    if !open {
        return Err("La sesión ya está terminada".into());
    }
    let pos = || -> Result<usize, String> {
        position
            .map(|p| p as usize)
            .filter(|p| *p < stage_count)
            .ok_or_else(|| "Etapa no válida".to_string())
    };
    match kind {
        EventKind::Pause if status != "active" => Err("La sesión ya está en pausa".into()),
        EventKind::Resume if status != "paused" => Err("La sesión no está en pausa".into()),
        EventKind::Pause | EventKind::Resume => Ok(()),
        EventKind::StageStart => {
            let p = pos()?;
            if status != "active" {
                return Err("Reanuda la sesión para cambiar de parte".into());
            }
            match t.stage_states[p] {
                StageState::Pending => Ok(()),
                StageState::Current => Err("La parte ya está en curso".into()),
                _ => Err("Esa parte ya terminó".into()),
            }
        }
        EventKind::StageComplete | EventKind::StageSkip if status != "active" => {
            Err("Reanuda la sesión para cambiar de parte".into())
        }
        EventKind::StageComplete => {
            let p = pos()?;
            if t.stage_states[p] == StageState::Current {
                Ok(())
            } else {
                Err("Solo se puede completar la parte en curso".into())
            }
        }
        EventKind::StageSkip => {
            let p = pos()?;
            match t.stage_states[p] {
                StageState::Pending | StageState::Current => Ok(()),
                _ => Err("Esa parte ya terminó".into()),
            }
        }
        EventKind::Start | EventKind::AutoPause | EventKind::Complete => {
            Err("Transición no permitida".into())
        }
    }
}

// ---------- Daily plan ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDomain {
    pub id: String,
    pub name: String,
    pub weekly_minutes: u32,
    pub priority_rank: Option<u32>,
    pub spent_week_seconds: i64,
    pub due_count: u32,
    pub new_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanInput {
    pub onboarding_completed: bool,
    pub domains: Vec<PlanDomain>,
    pub focus_default_minutes: u32,
    pub today_is_study_day: bool,
    pub today_available_minutes: u32,
    pub spent_today_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum DailyPlan {
    #[serde(rename = "ready", rename_all = "camelCase")]
    Ready {
        domain_id: String,
        domain_name: String,
        minutes: u32,
        stages: Vec<String>,
        reasons: Vec<String>,
        due_count: u32,
        new_count: u32,
    },
    #[serde(rename = "unavailable")]
    Unavailable { reason: String },
}

/// Recommended plan for today (see design: product conventions).
pub fn daily_plan(input: &PlanInput) -> DailyPlan {
    if !input.onboarding_completed {
        return DailyPlan::Unavailable {
            reason: "Completa tu perfil de aprendizaje para recibir un plan diario".into(),
        };
    }
    let pending = |d: &PlanDomain| i64::from(d.weekly_minutes) - d.spent_week_seconds / 60;
    let Some(d) = input.domains.iter().min_by(|a, b| {
        pending(b)
            .cmp(&pending(a))
            .then(
                a.priority_rank
                    .unwrap_or(u32::MAX)
                    .cmp(&b.priority_rank.unwrap_or(u32::MAX)),
            )
            .then(a.id.cmp(&b.id))
    }) else {
        return DailyPlan::Unavailable {
            reason: "No tienes dominios seleccionados en tu perfil".into(),
        };
    };
    let mut reasons = Vec::new();
    let left = pending(d);
    if left > 0 {
        reasons.push(format!(
            "{}: te quedan {left} min de {} esta semana, el que más tiene pendiente.",
            d.name, d.weekly_minutes
        ));
    } else {
        reasons.push(format!(
            "{}: ya cubriste sus {} min semanales; es el dominio con menos exceso o más prioridad.",
            d.name, d.weekly_minutes
        ));
    }
    let pref = input.focus_default_minutes.clamp(MIN_MINUTES, MAX_MINUTES);
    let minutes = if input.today_is_study_day && input.today_available_minutes > 0 {
        let avail = i64::from(input.today_available_minutes) - input.spent_today_seconds / 60;
        if avail < i64::from(MIN_MINUTES) {
            reasons.push(format!(
                "Hoy ya cubriste tu tiempo disponible; se propone el mínimo de {MIN_MINUTES} min."
            ));
            MIN_MINUTES
        } else if avail < i64::from(pref) {
            reasons.push(format!(
                "{avail} min: lo que te queda de tu tiempo disponible hoy."
            ));
            avail as u32
        } else {
            reasons.push(format!("{pref} min: tu duración por defecto."));
            pref
        }
    } else {
        reasons.push(format!(
            "Hoy no es día de estudio en tu perfil; se usa tu duración por defecto ({pref} min)."
        ));
        pref
    };
    let mut stages = Vec::new();
    if d.due_count > 0 {
        stages.push("warm_up".to_string());
        reasons.push(match d.due_count {
            1 => "Calentamiento: tienes 1 repaso vencido.".to_string(),
            n => format!("Calentamiento: tienes {n} repasos vencidos."),
        });
    }
    if d.new_count > 0 {
        stages.push("input".to_string());
        reasons.push(match d.new_count {
            1 => "Material nuevo: tienes 1 tarjeta sin estudiar.".to_string(),
            n => format!("Material nuevo: tienes {n} tarjetas sin estudiar."),
        });
    }
    stages.extend(["retrieval", "application", "reflection"].map(String::from));
    DailyPlan::Ready {
        domain_id: d.id.clone(),
        domain_name: d.name.clone(),
        minutes,
        stages,
        reasons,
        due_count: d.due_count,
        new_count: d.new_count,
    }
}

// ---------- Summary ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptBrief {
    pub interaction: Interaction,
    pub outcome: Option<String>,
    pub is_delayed: Option<bool>,
    pub dimension_key: String,
    pub dimension_label: String,
    pub item_ids: Vec<i64>,
    /// Assessed with a rubric (only those count as complete productions).
    pub rubric: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "FocusDimensionResult")]
pub struct DimensionResult {
    pub key: String,
    pub label: String,
    pub attempts: u32,
    pub success: u32,
    pub partial: u32,
    pub fail: u32,
}

/// What the session demonstrates, kept apart from the time spent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct FocusResults {
    pub reviews_completed: u32,
    pub reviews_success: u32,
    pub reviews_partial: u32,
    pub reviews_fail: u32,
    pub delayed_reviews_success: u32,
    pub tasks_completed: u32,
    pub productions_success: u32,
    pub by_dimension: Vec<DimensionResult>,
}

pub fn summarize(attempts: &[AttemptBrief]) -> FocusResults {
    let mut r = FocusResults::default();
    for a in attempts {
        let ok = a.outcome.as_deref() == Some("success");
        if is_retrieval(a.interaction) {
            r.reviews_completed += 1;
            match a.outcome.as_deref() {
                Some("success") => r.reviews_success += 1,
                Some("partial") => r.reviews_partial += 1,
                Some("fail") => r.reviews_fail += 1,
                _ => {}
            }
            if ok && a.is_delayed == Some(true) {
                r.delayed_reviews_success += 1;
            }
        } else {
            r.tasks_completed += 1;
            if ok && a.rubric {
                r.productions_success += 1;
            }
        }
        let pos = match r.by_dimension.iter().position(|d| d.key == a.dimension_key) {
            Some(p) => p,
            None => {
                r.by_dimension.push(DimensionResult {
                    key: a.dimension_key.clone(),
                    label: a.dimension_label.clone(),
                    attempts: 0,
                    success: 0,
                    partial: 0,
                    fail: 0,
                });
                r.by_dimension.len() - 1
            }
        };
        let d = &mut r.by_dimension[pos];
        d.attempts += 1;
        match a.outcome.as_deref() {
            Some("success") => d.success += 1,
            Some("partial") => d.partial += 1,
            Some("fail") => d.fail += 1,
            _ => {}
        }
    }
    r
}

/// Cards touched by the session (attempts, studied, created), in first-seen order.
pub fn touched_items(attempts: &[AttemptBrief], studied: &[i64], created: &[i64]) -> Vec<i64> {
    let mut seen = BTreeSet::new();
    attempts
        .iter()
        .flat_map(|a| a.item_ids.iter().copied())
        .chain(studied.iter().copied())
        .chain(created.iter().copied())
        .filter(|id| seen.insert(*id))
        .collect()
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
