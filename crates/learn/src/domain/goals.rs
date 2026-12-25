//! Learning goals (Phase 9): validation, deterministic measurement text, pace and milestones.
//! Pure logic: the repository (`db::goals`) supplies the counts. No global score exists: every
//! goal is measured on its own. Priorities 1-3 and the status order are product conventions.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::historical_date::iso_day_number;
use super::knowledge::{KnowledgeStatus, SHORT_TEXT_MAX};
use crate::error::Issue;

pub const TITLE_MAX: usize = 200;
pub const TARGET_MAX: i64 = 100_000;
/// Milestones, cards or skills of a goal.
pub const LINKS_MAX: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "GoalMeasureKind")]
pub enum MeasureKind {
    CardsCreated,
    CardsStatus,
    PracticeSuccesses,
    ManualChecks,
}

impl MeasureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CardsCreated => "cards_created",
            Self::CardsStatus => "cards_status",
            Self::PracticeSuccesses => "practice_successes",
            Self::ManualChecks => "manual_checks",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::CardsCreated,
            Self::CardsStatus,
            Self::PracticeSuccesses,
            Self::ManualChecks,
        ]
        .into_iter()
        .find(|k| k.as_str() == s)
    }
}

/// Scope filters of the measurement. All optional; `linked_cards` restricts to the goal's cards.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "learn/", rename = "GoalMeasure")]
pub struct Measure {
    pub card_type_key: Option<String>,
    pub topic_id: Option<i64>,
    pub min_status: Option<String>,
    pub method_key: Option<String>,
    pub linked_cards: bool,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalMilestoneInput")]
pub struct MilestoneInput {
    /// Existing milestone to keep (preserves its done mark); `None` creates a new one.
    #[serde(default)]
    pub id: Option<i64>,
    pub title: String,
    pub target_value: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct GoalInput {
    pub domain_id: String,
    pub title: String,
    #[serde(default)]
    pub start_level: String,
    pub target_value: i64,
    #[serde(default)]
    pub unit: String,
    pub deadline_on: Option<String>,
    pub priority: i64,
    pub measure_kind: MeasureKind,
    #[serde(default)]
    pub measure: Measure,
    pub started_on: Option<String>,
    #[serde(default)]
    pub milestones: Vec<MilestoneInput>,
    #[serde(default)]
    pub card_ids: Vec<i64>,
    #[serde(default)]
    pub skill_keys: Vec<String>,
}

pub fn is_valid_date(s: &str) -> bool {
    s.len() == 10 && iso_day_number(s).is_some_and(|d| super::review::local_date_string(d) == s)
}

pub fn validate(i: &GoalInput) -> Vec<Issue> {
    let mut v = Vec::new();
    let t = i.title.trim();
    if t.is_empty() || t.chars().count() > TITLE_MAX {
        v.push(Issue::new(
            "title",
            "El título es obligatorio (máx. 200 caracteres)",
        ));
    }
    if i.start_level.chars().count() > SHORT_TEXT_MAX {
        v.push(Issue::new(
            "startLevel",
            format!("Escribe como mucho {SHORT_TEXT_MAX} caracteres"),
        ));
    }
    if i.unit.chars().count() > TITLE_MAX {
        v.push(Issue::new(
            "unit",
            format!("Escribe como mucho {TITLE_MAX} caracteres"),
        ));
    }
    for (path, len) in [
        ("milestones", i.milestones.len()),
        ("cardIds", i.card_ids.len()),
        ("skillKeys", i.skill_keys.len()),
    ] {
        if len > LINKS_MAX {
            v.push(Issue::new(path, format!("Como mucho {LINKS_MAX}")));
        }
    }
    if !(1..=TARGET_MAX).contains(&i.target_value) {
        v.push(Issue::new(
            "targetValue",
            "El objetivo debe ser un número entre 1 y 100000",
        ));
    }
    if !(1..=3).contains(&i.priority) {
        v.push(Issue::new("priority", "La prioridad va de 1 a 3"));
    }
    if let Some(d) = &i.deadline_on {
        if !is_valid_date(d) {
            v.push(Issue::new(
                "deadlineOn",
                "Fecha límite no válida (AAAA-MM-DD)",
            ));
        }
    }
    if let Some(d) = &i.started_on {
        if !is_valid_date(d) {
            v.push(Issue::new(
                "startedOn",
                "Fecha de inicio no válida (AAAA-MM-DD)",
            ));
        }
    }
    if let (Some(a), Some(b)) = (&i.started_on, &i.deadline_on) {
        if is_valid_date(a) && is_valid_date(b) && b < a {
            v.push(Issue::new(
                "deadlineOn",
                "La fecha límite es anterior al inicio",
            ));
        }
    }
    if let Some(s) = &i.measure.min_status {
        if KnowledgeStatus::parse(s).is_none() {
            v.push(Issue::new("measure.minStatus", "Estado no válido"));
        }
    }
    if i.measure_kind == MeasureKind::CardsStatus && i.measure.min_status.is_none() {
        v.push(Issue::new(
            "measure.minStatus",
            "Elige el estado que deben alcanzar las tarjetas",
        ));
    }
    if i.measure.linked_cards && i.card_ids.is_empty() && i.measure_kind == MeasureKind::CardsStatus
    {
        v.push(Issue::new(
            "cardIds",
            "Elige al menos una tarjeta o cuenta todas",
        ));
    }
    if i.measure_kind == MeasureKind::PracticeSuccesses
        && i.measure.method_key.is_none()
        && i.skill_keys.is_empty()
    {
        v.push(Issue::new(
            "measure.methodKey",
            "Indica un método o vincula una habilidad",
        ));
    }
    for (n, m) in i.milestones.iter().enumerate() {
        let t = m.title.trim();
        if t.is_empty() || t.chars().count() > TITLE_MAX {
            v.push(Issue::new(
                format!("milestones.{n}.title"),
                format!("El hito necesita título (máx. {TITLE_MAX} caracteres)"),
            ));
        }
        if let Some(t) = m.target_value {
            if !(1..=i.target_value.max(1)).contains(&t) {
                v.push(Issue::new(
                    format!("milestones.{n}.targetValue"),
                    "El valor del hito debe estar entre 1 y el objetivo",
                ));
            }
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalMeasured")]
pub struct Progress {
    pub current: i64,
    pub target: i64,
    pub explanation: String,
}

/// Human-readable account of how the figure was computed (method, scope and start date).
/// Where the number of a goal comes from, in the words of the screens.
pub fn explain(kind: MeasureKind, m: &Measure, linked: usize) -> String {
    let scope = if m.linked_cards {
        format!(" de las {linked} que has elegido")
    } else {
        let mut parts = String::new();
        if m.card_type_key.is_some() {
            parts.push_str(" de ese tipo");
        }
        if m.topic_id.is_some() {
            parts.push_str(" del tema elegido");
        }
        parts
    };
    match kind {
        MeasureKind::CardsCreated => {
            format!("Cuenta las tarjetas{scope} que creas tú; las que trae la app no.")
        }
        MeasureKind::CardsStatus => {
            let what = match m.min_status.as_deref().and_then(KnowledgeStatus::parse) {
                Some(KnowledgeStatus::Applied) => {
                    "que has usado de verdad y has anotado en su ficha"
                }
                Some(KnowledgeStatus::Consolidated | KnowledgeStatus::Consolidating) => {
                    "que recuerdas también al cabo de mucho tiempo"
                }
                Some(KnowledgeStatus::Retrieved) => "que has recordado sin mirar",
                Some(KnowledgeStatus::Practiced) => "que ya reconoces",
                _ => "que has empezado a estudiar",
            };
            format!("Cuenta las tarjetas{scope} {what}.")
        }
        MeasureKind::PracticeSuccesses => {
            "Cuenta las veces que esa práctica te sale bien.".to_string()
        }
        MeasureKind::ManualChecks => "Cuenta las veces que lo apuntas tú.".to_string(),
    }
}

/// A milestone with a target value counts as reached when the measured progress reaches it;
/// otherwise only the manual mark (`done`) counts. The stored milestone is never changed.
pub fn milestone_reached(target: Option<i64>, done: bool, current: i64) -> bool {
    done || target.is_some_and(|t| current >= t)
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
#[ts(export, export_to = "learn/", rename = "GoalDeadline")]
pub enum Deadline {
    None,
    /// Units per week still needed (informative only).
    Pace {
        per_week: f64,
        days_left: i64,
    },
    /// Neutral notice: no counter of days overdue is exposed.
    Passed,
    Achieved,
}

pub fn deadline_state(
    current: i64,
    target: i64,
    deadline_on: Option<&str>,
    today_day: i64,
) -> Deadline {
    if current >= target {
        return Deadline::Achieved;
    }
    let Some(d) = deadline_on.and_then(iso_day_number) else {
        return Deadline::None;
    };
    let left = d - today_day;
    if left < 0 {
        return Deadline::Passed;
    }
    let weeks = (left.max(1) as f64) / 7.0;
    let per_week = ((target - current) as f64 / weeks * 10.0).round() / 10.0;
    Deadline::Pace {
        per_week,
        days_left: left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> GoalInput {
        GoalInput {
            domain_id: "english".into(),
            title: "Aprender 100 expresiones".into(),
            start_level: "B1".into(),
            target_value: 100,
            unit: "expresiones".into(),
            deadline_on: None,
            priority: 2,
            measure_kind: MeasureKind::CardsStatus,
            measure: Measure {
                card_type_key: Some("expression".into()),
                min_status: Some("consolidated".into()),
                ..Default::default()
            },
            started_on: Some("2026-12-01".into()),
            milestones: vec![],
            card_ids: vec![],
            skill_keys: vec![],
        }
    }

    #[test]
    fn valid_goal_passes_and_problems_are_reported() {
        assert!(validate(&input()).is_empty());
        let mut i = input();
        i.title = " ".into();
        i.target_value = 0;
        i.priority = 4;
        i.deadline_on = Some("2026-02-30".into());
        i.start_level = "a".repeat(SHORT_TEXT_MAX + 1);
        i.unit = "a".repeat(TITLE_MAX + 1);
        i.milestones = vec![
            MilestoneInput {
                id: None,
                title: "a".repeat(TITLE_MAX + 1),
                target_value: None,
            };
            LINKS_MAX + 1
        ];
        let paths: Vec<_> = validate(&i).into_iter().map(|x| x.path).collect();
        for p in [
            "title",
            "targetValue",
            "priority",
            "deadlineOn",
            "startLevel",
            "unit",
            "milestones",
            "milestones.0.title",
        ] {
            assert!(paths.contains(&p.to_string()), "{p}");
        }
    }

    #[test]
    fn deadline_before_start_and_status_rules() {
        let mut i = input();
        i.deadline_on = Some("2026-11-30".into());
        assert!(validate(&i).iter().any(|x| x.path == "deadlineOn"));
        let mut i = input();
        i.measure.min_status = None;
        assert!(validate(&i).iter().any(|x| x.path == "measure.minStatus"));
    }

    #[test]
    fn practice_goal_needs_method_or_skill() {
        let mut i = input();
        i.measure_kind = MeasureKind::PracticeSuccesses;
        i.measure = Measure::default();
        assert!(!validate(&i).is_empty());
        i.skill_keys = vec!["speaking".into()];
        assert!(validate(&i).is_empty());
    }

    #[test]
    fn milestone_value_cannot_exceed_target() {
        let mut i = input();
        i.milestones = vec![MilestoneInput {
            id: None,
            title: "25".into(),
            target_value: Some(150),
        }];
        assert!(validate(&i)
            .iter()
            .any(|x| x.path == "milestones.0.targetValue"));
    }

    #[test]
    fn automatic_milestone_does_not_change_manual_mark() {
        assert!(milestone_reached(Some(25), false, 25));
        assert!(!milestone_reached(Some(25), false, 24));
        assert!(milestone_reached(None, true, 0));
        assert!(!milestone_reached(None, false, 99));
    }

    #[test]
    fn pace_is_informative_and_passed_deadline_is_neutral() {
        let today = iso_day_number("2026-12-10").unwrap();
        match deadline_state(30, 100, Some("2027-01-07"), today) {
            Deadline::Pace {
                per_week,
                days_left,
            } => {
                assert_eq!(days_left, 28);
                assert!((per_week - 17.5).abs() < 1e-9);
            }
            o => panic!("{o:?}"),
        }
        assert_eq!(
            deadline_state(30, 100, Some("2026-12-01"), today),
            Deadline::Passed
        );
        assert_eq!(deadline_state(30, 100, None, today), Deadline::None);
        assert_eq!(
            deadline_state(100, 100, Some("2026-12-01"), today),
            Deadline::Achieved
        );
    }

    #[test]
    fn explanation_states_method_scope_and_start() {
        let i = input();
        let e = explain(i.measure_kind, &i.measure, 0);
        assert_eq!(
            e,
            "Cuenta las tarjetas de ese tipo que recuerdas también al cabo de mucho tiempo."
        );
        let used = Measure {
            min_status: Some("applied".into()),
            ..i.measure
        };
        assert!(explain(i.measure_kind, &used, 0).contains("anotado en su ficha"));
        let e = explain(MeasureKind::CardsCreated, &Measure::default(), 0);
        assert!(e.contains("creas tú"));
    }
}
