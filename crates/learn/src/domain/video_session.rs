//! Pure rules for video sessions: pause prompts, activity rotation, response validation and the
//! recall window. No I/O, no LLM: every activity has fixed instructions, fields and rubrics.
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use ts_rs::TS;

use crate::domain::focus::{self, Event, EventKind, RECOVERY_IDLE_SECONDS};
use crate::error::Issue;

/// Default interval between pause prompts when the user has none yet (product convention, not a
/// value from the literature; configurable per session).
pub const DEFAULT_PAUSE_MINUTES: u32 = 10;
pub const MIN_PAUSE_MINUTES: u32 = 2;
pub const MAX_PAUSE_MINUTES: u32 = 60;
/// A snoozed prompt comes back after this many seconds.
pub const SNOOZE_SECONDS: u32 = 60;
pub const MAX_FIELD_CHARS: usize = 20_000;
pub const MAX_ITEMS: usize = 100;

pub fn validate_pause(interval: Option<u32>) -> Result<(), String> {
    match interval {
        Some(m) if !(MIN_PAUSE_MINUTES..=MAX_PAUSE_MINUTES).contains(&m) => Err(format!(
            "El intervalo debe estar entre {MIN_PAUSE_MINUTES} y {MAX_PAUSE_MINUTES} minutos"
        )),
        _ => Ok(()),
    }
}

/// Position at which the next prompt is due; `None` in continuous viewing.
pub fn next_pause_at(last_pause_position: u32, interval: Option<u32>) -> Option<u32> {
    interval.map(|m| last_pause_position.saturating_add(m * 60))
}

pub fn due_pause(position: u32, last_pause_position: u32, interval: Option<u32>) -> bool {
    next_pause_at(last_pause_position, interval).is_some_and(|at| position >= at)
}

/// `last_pause_position` that makes the next prompt come back `SNOOZE_SECONDS` after `position`.
pub fn snoozed_last_pause(position: u32, interval: u32) -> u32 {
    (position + SNOOZE_SECONDS).saturating_sub(interval * 60)
}

/// The activity proposed at a prompt: the chosen ones in turn.
pub fn rotate(keys: &[String], prompt_count: u32) -> Option<&str> {
    if keys.is_empty() {
        None
    } else {
        Some(keys[prompt_count as usize % keys.len()].as_str())
    }
}

/// Active (watching) seconds, from the session events.
pub fn active_seconds(events: &[Event], now: i64) -> i64 {
    focus::timeline(events, 0, now).active_seconds
}

/// If the clock is running but the session was not seen for `RECOVERY_IDLE_SECONDS`, the time at
/// which it is considered interrupted (the last time it was seen), to pause it there.
pub fn idle_pause_at(events: &[Event], last_seen: i64, now: i64) -> Option<i64> {
    let t = focus::timeline(events, 0, now);
    if !t.running {
        return None;
    }
    let last = t.last_event_at.map_or(last_seen, |e| e.max(last_seen));
    (now - last > RECOVERY_IDLE_SECONDS).then_some(last)
}

/// Allowed transitions: pause/auto_pause from active, resume from paused, complete from open.
pub fn check_event(status: &str, kind: EventKind) -> Result<(), String> {
    let ok = matches!(
        (status, kind),
        (
            "active",
            EventKind::Pause | EventKind::AutoPause | EventKind::Complete
        ) | ("paused", EventKind::Resume | EventKind::Complete)
    );
    if ok {
        Ok(())
    } else {
        Err("Esa acción no es posible en el estado actual de la sesión".into())
    }
}

// ---------- activity fields ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "PauseFieldKind")]
pub enum FieldKind {
    Text,
    LongText,
    Items,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "learn/", rename = "PauseFieldDef")]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
}

/// Validates a response against the activity fields and returns it normalized: text trimmed,
/// items trimmed without empty entries. At least one field must have content.
pub fn validate_response(fields: &[FieldDef], response: &Value) -> Result<Value, Vec<Issue>> {
    let Some(obj) = response.as_object() else {
        return Err(vec![Issue::new("response", "Respuesta no válida")]);
    };
    let mut out = Map::new();
    let mut issues = vec![];
    let mut any = false;
    for f in fields {
        let path = format!("response.{}", f.key);
        match (f.kind, obj.get(&f.key)) {
            (_, None | Some(Value::Null)) => {
                out.insert(
                    f.key.clone(),
                    if f.kind == FieldKind::Items {
                        json!([])
                    } else {
                        json!("")
                    },
                );
            }
            (FieldKind::Text | FieldKind::LongText, Some(Value::String(s))) => {
                let s = s.trim();
                if s.chars().count() > MAX_FIELD_CHARS {
                    issues.push(Issue::new(
                        &path,
                        format!("«{}» es demasiado largo", f.label),
                    ));
                }
                any |= !s.is_empty();
                out.insert(f.key.clone(), json!(s));
            }
            (FieldKind::Items, Some(Value::Array(a))) => {
                let mut items = vec![];
                for v in a {
                    match v.as_str() {
                        Some(s) if s.chars().count() <= MAX_FIELD_CHARS => {
                            if !s.trim().is_empty() {
                                items.push(s.trim().to_string());
                            }
                        }
                        _ => issues.push(Issue::new(
                            &path,
                            format!("«{}» tiene un elemento no válido", f.label),
                        )),
                    }
                }
                if items.len() > MAX_ITEMS {
                    issues.push(Issue::new(
                        &path,
                        format!("«{}» admite hasta {MAX_ITEMS} elementos", f.label),
                    ));
                }
                any |= !items.is_empty();
                out.insert(f.key.clone(), json!(items));
            }
            _ => issues.push(Issue::new(
                &path,
                format!("«{}» no tiene el formato esperado", f.label),
            )),
        }
    }
    if issues.is_empty() && !any {
        issues.push(Issue::new("response", "Escribe algo antes de guardar"));
    }
    if issues.is_empty() {
        Ok(Value::Object(out))
    } else {
        Err(issues)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum RecallLevel {
    Main,
    Partial,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct SelfCheck {
    /// Rubric criteria the user ticked.
    #[serde(default)]
    pub criteria: Vec<String>,
    /// "Pause and recall": how much of the segment was remembered.
    #[serde(default)]
    pub recall: Option<RecallLevel>,
}

pub fn validate_self_check(
    s: &SelfCheck,
    criteria_keys: &[String],
    retrieval_first: bool,
) -> Result<(), Vec<Issue>> {
    let mut issues = vec![];
    for c in &s.criteria {
        if !criteria_keys.contains(c) {
            issues.push(Issue::new(
                "selfCheck.criteria",
                format!("Criterio desconocido: {c}"),
            ));
        }
    }
    if s.recall.is_some() && !retrieval_first {
        issues.push(Issue::new(
            "selfCheck.recall",
            "Esta actividad no pide valorar el recuerdo",
        ));
    }
    if retrieval_first && s.recall.is_none() {
        issues.push(Issue::new("selfCheck.recall", "Indica cuánto recordabas"));
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// Inclusive window `[from, to]` of a segment (from the previous pause to the current position).
pub fn recall_window(last_pause: u32, position: u32) -> (u32, u32) {
    (last_pause.min(position), position)
}

pub fn in_window(seconds: Option<u32>, window: (u32, u32)) -> bool {
    seconds.is_some_and(|s| s >= window.0 && s <= window.1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "VideoNoteKind")]
pub enum NoteKind {
    Note,
    Question,
    Concept,
    Verify,
}

impl NoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Question => "question",
            Self::Concept => "concept",
            Self::Verify => "verify",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "note" => Self::Note,
            "question" => Self::Question,
            "concept" => Self::Concept,
            "verify" => Self::Verify,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "PredictionOutcome")]
pub enum Outcome {
    Correct,
    Partial,
    Wrong,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Partial => "partial",
            Self::Wrong => "wrong",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: EventKind, at: i64) -> Event {
        Event {
            kind,
            position: None,
            at,
        }
    }

    #[test]
    fn pause_interval_bounds() {
        assert!(validate_pause(None).is_ok());
        assert!(validate_pause(Some(2)).is_ok());
        assert!(validate_pause(Some(60)).is_ok());
        assert!(validate_pause(Some(1)).is_err());
        assert!(validate_pause(Some(61)).is_err());
    }

    #[test]
    fn prompt_due_every_interval_and_never_when_continuous() {
        assert!(!due_pause(479, 0, Some(8)));
        assert!(due_pause(480, 0, Some(8)));
        assert!(!due_pause(959, 480, Some(8)));
        assert!(due_pause(960, 480, Some(8)));
        assert!(!due_pause(100_000, 0, None));
        assert_eq!(next_pause_at(480, Some(8)), Some(960));
        assert_eq!(next_pause_at(0, None), None);
    }

    #[test]
    fn snooze_brings_the_prompt_back_in_a_minute() {
        let last = snoozed_last_pause(480, 8);
        assert_eq!(next_pause_at(last, Some(8)), Some(540));
        assert_eq!(snoozed_last_pause(0, 10), 0); // saturates
    }

    #[test]
    fn activities_rotate_in_turn() {
        let keys = vec!["a".to_string(), "b".to_string()];
        let seq: Vec<_> = (0..5).map(|i| rotate(&keys, i).unwrap()).collect();
        assert_eq!(seq, ["a", "b", "a", "b", "a"]);
        assert_eq!(rotate(&[], 3), None);
    }

    #[test]
    fn watched_time_excludes_pauses() {
        // 10 min watched, 5 paused, 7 watched.
        let e = [
            ev(EventKind::Start, 0),
            ev(EventKind::Pause, 600),
            ev(EventKind::Resume, 900),
            ev(EventKind::Complete, 1320),
        ];
        assert_eq!(active_seconds(&e, 5000), 17 * 60);
    }

    #[test]
    fn an_abandoned_running_session_is_paused_where_it_was_last_seen() {
        let e = [ev(EventKind::Start, 0)];
        assert_eq!(idle_pause_at(&e, 100, 100 + RECOVERY_IDLE_SECONDS), None);
        assert_eq!(
            idle_pause_at(&e, 100, 100 + RECOVERY_IDLE_SECONDS + 1),
            Some(100)
        );
        let paused = [ev(EventKind::Start, 0), ev(EventKind::Pause, 10)];
        assert_eq!(idle_pause_at(&paused, 10, 10_000), None);
    }

    #[test]
    fn event_transitions() {
        assert!(check_event("active", EventKind::Pause).is_ok());
        assert!(check_event("paused", EventKind::Resume).is_ok());
        assert!(check_event("paused", EventKind::Pause).is_err());
        assert!(check_event("active", EventKind::Resume).is_err());
        assert!(check_event("completed", EventKind::Complete).is_err());
    }

    fn fields() -> Vec<FieldDef> {
        vec![
            FieldDef {
                key: "words".into(),
                label: "Vocabulario".into(),
                kind: FieldKind::Items,
            },
            FieldDef {
                key: "note".into(),
                label: "Nota".into(),
                kind: FieldKind::LongText,
            },
        ]
    }

    #[test]
    fn response_is_normalized() {
        let r = validate_response(
            &fields(),
            &json!({"words": [" to bolster ", "", "to wane"], "note": "  hola "}),
        )
        .unwrap();
        assert_eq!(
            r,
            json!({"words": ["to bolster", "to wane"], "note": "hola"})
        );
        // A missing field becomes empty.
        let r = validate_response(&fields(), &json!({"words": ["x"]})).unwrap();
        assert_eq!(r["note"], json!(""));
    }

    #[test]
    fn response_needs_content_and_the_right_shape() {
        assert!(validate_response(&fields(), &json!({"words": ["", "  "], "note": " "})).is_err());
        assert!(validate_response(&fields(), &json!({"words": "no es lista"})).is_err());
        assert!(validate_response(&fields(), &json!({"words": [1]})).is_err());
        assert!(validate_response(&fields(), &json!("x")).is_err());
        let long = "a".repeat(MAX_FIELD_CHARS + 1);
        assert!(validate_response(&fields(), &json!({"note": long})).is_err());
    }

    #[test]
    fn self_check_rules() {
        let keys = vec!["rule".to_string()];
        let ok = SelfCheck {
            criteria: vec!["rule".into()],
            recall: None,
        };
        assert!(validate_self_check(&ok, &keys, false).is_ok());
        let unknown = SelfCheck {
            criteria: vec!["zzz".into()],
            recall: None,
        };
        assert!(validate_self_check(&unknown, &keys, false).is_err());
        let recall = SelfCheck {
            criteria: vec![],
            recall: Some(RecallLevel::Partial),
        };
        assert!(validate_self_check(&recall, &[], true).is_ok());
        assert!(validate_self_check(&recall, &[], false).is_err());
        assert!(validate_self_check(&SelfCheck::default(), &[], true).is_err());
    }

    #[test]
    fn recall_window_is_inclusive() {
        assert_eq!(recall_window(480, 960), (480, 960));
        assert_eq!(recall_window(900, 100), (100, 100));
        assert!(in_window(Some(480), (480, 960)));
        assert!(in_window(Some(960), (480, 960)));
        assert!(!in_window(Some(961), (480, 960)));
        assert!(!in_window(None, (0, 10)));
    }
}
