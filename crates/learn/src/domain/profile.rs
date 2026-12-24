//! Learning profile data types shared by rules, repository and IPC.
use serde::{Deserialize, Serialize};

pub const CEFR_LEVELS: [&str; 6] = ["A1", "A2", "B1", "B2", "C1", "C2"];
pub const TIME_SLOTS: [&str; 4] = ["morning", "midday", "afternoon", "night"];
pub const UI_LANGUAGES: [&str; 2] = ["es", "en"];
pub const VIDEO_SOURCES: [&str; 5] = [
    "documentaries",
    "youtube",
    "lectures",
    "talks",
    "interviews",
];
pub const FOCUS_MINUTES: [u32; 4] = [15, 25, 45, 60];
pub const WALK_TALK_MINUTES: [u32; 5] = [10, 20, 30, 45, 60];
pub const VIDEO_MINUTES: std::ops::RangeInclusive<u32> = 15..=60;
pub const GENERIC_GROUP: &str = "topic";

/// Onboarding steps, in order.
pub const STEP_PROFILE: u8 = 1;
pub const STEP_DOMAINS: u8 = 2;
pub const STEP_DOMAIN_CONFIG: u8 = 3;
pub const STEP_FORMATS: u8 = 4;
pub const STEP_BUDGET: u8 = 5;
pub const STEP_SUMMARY: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionType {
    Focus,
    Video,
    WalkTalk,
}

impl SessionType {
    pub const ALL: [SessionType; 3] = [Self::Focus, Self::Video, Self::WalkTalk];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Focus => "focus",
            Self::Video => "video",
            Self::WalkTalk => "walk_talk",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalProfile {
    pub nickname: String,
    pub ui_language: String,
    pub preferred_time_slots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedOption {
    pub option_id: i64,
    pub importance: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainConfig {
    pub domain_id: String,
    pub is_selected: bool,
    pub priority_rank: Option<u32>,
    pub interest_level: u8,
    pub perceived_level: Option<u8>,
    pub desired_outcome: String,
    pub weekly_minutes: u32,
    pub preferred_format: SessionType,
    pub study_material: String,
    pub selected_options: Vec<SelectedOption>,
}

/// A level goal. `skill_key = None` is the domain-wide level (e.g. overall CEFR).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelGoal {
    pub domain_id: String,
    pub skill_key: Option<String>,
    pub framework: Option<String>,
    pub current_level: Option<String>,
    pub target_level: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityDay {
    pub day_of_week: u8,
    pub is_study_day: bool,
    pub available_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPreference {
    pub session_type: SessionType,
    pub enabled: bool,
    pub default_minutes: u32,
    pub preferred_days: Vec<u8>,
    pub default_activity: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningBudget {
    pub daily_minutes: u32,
    pub sessions_per_week: u32,
    pub weekly_minutes: u32,
    pub review_share_pct: u32,
    pub max_new_concepts: u32,
}

/// Everything the user configures. Saved as a whole on every step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileData {
    pub profile: PersonalProfile,
    pub domain_configs: Vec<DomainConfig>,
    pub goals: Vec<LevelGoal>,
    pub availability: Vec<AvailabilityDay>,
    pub sessions: Vec<SessionPreference>,
    pub budget: LearningBudget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainOption {
    pub id: i64,
    pub group_key: String,
    pub key: String,
    pub label: String,
    pub is_builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningDomain {
    pub id: String,
    pub name: String,
    pub is_builtin: bool,
    pub options: Vec<DomainOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningProfile {
    pub data: ProfileData,
    pub catalog: Vec<LearningDomain>,
    pub onboarding_step: u8,
    pub onboarding_completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProfileInput {
    pub data: ProfileData,
    /// Highest onboarding step the user has completed (0–6).
    pub completed_step: u8,
    /// True when the user confirms the summary.
    pub complete: bool,
}

pub fn cefr_index(level: &str) -> Option<usize> {
    CEFR_LEVELS.iter().position(|l| *l == level)
}

/// Sum of minutes on study days.
pub fn weekly_availability_minutes(days: &[AvailabilityDay]) -> u32 {
    days.iter()
        .filter(|d| d.is_study_day)
        .fold(0u32, |acc, d| acc.saturating_add(d.available_minutes))
}

/// Sum of weekly minutes allocated to selected domains.
pub fn allocated_minutes(configs: &[DomainConfig]) -> u32 {
    configs
        .iter()
        .filter(|c| c.is_selected)
        .fold(0u32, |acc, c| acc.saturating_add(c.weekly_minutes))
}

/// Deterministic, readable id from a free-text name ("Filosofía" → "filosofia").
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in name.trim().to_lowercase().chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if mapped.is_ascii_alphanumeric() {
            out.push(mapped);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        "custom".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_strips_accents_and_symbols() {
        assert_eq!(slugify("Filosofía"), "filosofia");
        assert_eq!(slugify("  Imperio  otomano!! "), "imperio-otomano");
        assert_eq!(slugify("¿?"), "custom");
    }

    #[test]
    fn weekly_availability_counts_only_study_days() {
        let days: Vec<AvailabilityDay> = (0..7)
            .map(|d| AvailabilityDay {
                day_of_week: d,
                is_study_day: d < 5,
                available_minutes: 30,
            })
            .collect();
        assert_eq!(weekly_availability_minutes(&days), 150);
    }

    #[test]
    fn session_type_round_trip() {
        for t in SessionType::ALL {
            assert_eq!(SessionType::parse(t.as_str()), Some(t));
        }
        assert_eq!(
            serde_json::to_value(SessionType::WalkTalk).unwrap(),
            "walk_talk"
        );
    }
}
