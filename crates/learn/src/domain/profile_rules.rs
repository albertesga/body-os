//! Deterministic validation of the learning profile. Source of truth for the frontend's mirror checks.
use std::collections::HashSet;

use super::profile::*;
use crate::error::Issue;

pub const NICKNAME_MAX: usize = 60;
pub const OUTCOME_MAX: usize = 500;
pub const MATERIAL_MAX: usize = 1000;
pub const ACTIVITY_MAX: usize = 200;
pub const AVAILABLE_MINUTES_MAX: u32 = 720;
pub const DOMAIN_WEEKLY_MINUTES_MAX: u32 = 5040;

/// Control characters and bidi overrides make text misleading or invisible.
pub fn has_unsafe_chars(s: &str) -> bool {
    s.chars().any(|c| {
        (c.is_control() && c != '\n' && c != '\t')
            || ('\u{202A}'..='\u{202E}').contains(&c)
            || ('\u{2066}'..='\u{2069}').contains(&c)
    })
}

/// Result of validating a profile: blocking errors and non-blocking warnings.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Validation {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Validation {
    fn err(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.errors.push(Issue::new(path, msg));
    }
    fn warn(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.warnings.push(Issue::new(path, msg));
    }
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Validates `data` given the onboarding progress and the domain catalog.
/// Requirements that belong to a step are enforced once that step is completed.
pub fn validate(
    data: &ProfileData,
    completed_step: u8,
    complete: bool,
    catalog: &[LearningDomain],
) -> Validation {
    let mut v = Validation::default();
    if completed_step > STEP_SUMMARY {
        v.err("completedStep", "Paso de onboarding no válido");
    }
    if complete && completed_step < STEP_SUMMARY {
        v.err(
            "complete",
            "Completa todos los pasos antes de terminar el onboarding",
        );
    }
    validate_profile(&mut v, &data.profile);
    validate_domains(&mut v, data, completed_step, catalog);
    validate_sessions(&mut v, &data.sessions, completed_step);
    validate_availability(&mut v, &data.availability);
    validate_budget(&mut v, data, completed_step);
    v
}

fn validate_profile(v: &mut Validation, p: &PersonalProfile) {
    let len = p.nickname.trim().chars().count();
    if len > NICKNAME_MAX {
        v.err(
            "profile.nickname",
            format!("Máximo {NICKNAME_MAX} caracteres"),
        );
    }
    if has_unsafe_chars(&p.nickname) {
        v.err("profile.nickname", "Contiene caracteres no permitidos");
    }
    if !UI_LANGUAGES.contains(&p.ui_language.as_str()) {
        v.err("profile.uiLanguage", "Idioma no soportado");
    }
    let mut seen = HashSet::new();
    for slot in &p.preferred_time_slots {
        if !TIME_SLOTS.contains(&slot.as_str()) || !seen.insert(slot) {
            v.err(
                "profile.preferredTimeSlots",
                "Franja horaria no válida o repetida",
            );
        }
    }
}

fn validate_domains(v: &mut Validation, data: &ProfileData, step: u8, catalog: &[LearningDomain]) {
    let mut seen = HashSet::new();
    let mut ranks = Vec::new();
    for (i, c) in data.domain_configs.iter().enumerate() {
        let path = format!("domainConfigs.{i}");
        let Some(domain) = catalog.iter().find(|d| d.id == c.domain_id) else {
            v.err(format!("{path}.domainId"), "Dominio desconocido");
            continue;
        };
        if !seen.insert(&c.domain_id) {
            v.err(format!("{path}.domainId"), "Dominio repetido");
        }
        if !(1..=5).contains(&c.interest_level) {
            v.err(format!("{path}.interestLevel"), "El interés va de 1 a 5");
        }
        if let Some(l) = c.perceived_level {
            if !(1..=5).contains(&l) {
                v.err(
                    format!("{path}.perceivedLevel"),
                    "El nivel percibido va de 1 a 5",
                );
            }
        }
        if c.weekly_minutes > DOMAIN_WEEKLY_MINUTES_MAX {
            v.err(
                format!("{path}.weeklyMinutes"),
                "Minutos semanales fuera de rango",
            );
        }
        if c.desired_outcome.chars().count() > OUTCOME_MAX {
            v.err(
                format!("{path}.desiredOutcome"),
                format!("Máximo {OUTCOME_MAX} caracteres"),
            );
        }
        if c.study_material.chars().count() > MATERIAL_MAX {
            v.err(
                format!("{path}.studyMaterial"),
                format!("Máximo {MATERIAL_MAX} caracteres"),
            );
        }
        let mut opts = HashSet::new();
        for (j, o) in c.selected_options.iter().enumerate() {
            if !domain.options.iter().any(|d| d.id == o.option_id) || !opts.insert(o.option_id) {
                v.err(
                    format!("{path}.selectedOptions.{j}"),
                    "Opción no válida para este dominio",
                );
            }
            if let Some(imp) = o.importance {
                if !(1..=5).contains(&imp) {
                    v.err(
                        format!("{path}.selectedOptions.{j}.importance"),
                        "La importancia va de 1 a 5",
                    );
                }
            }
        }
        match (c.is_selected, c.priority_rank) {
            (true, Some(r)) => ranks.push(r),
            (true, None) if step >= STEP_DOMAINS => v.err(
                format!("{path}.priorityRank"),
                "Falta la prioridad del dominio",
            ),
            (false, Some(_)) => v.err(
                format!("{path}.priorityRank"),
                "Un dominio no seleccionado no tiene prioridad",
            ),
            _ => {}
        }
    }
    let selected = data.domain_configs.iter().filter(|c| c.is_selected).count();
    if step >= STEP_DOMAINS && selected == 0 {
        v.err(
            "domainConfigs",
            "Selecciona al menos un área de aprendizaje",
        );
    }
    ranks.sort_unstable();
    if !ranks.is_empty() && ranks != (1..=ranks.len() as u32).collect::<Vec<_>>() {
        v.err(
            "domainConfigs",
            "Las prioridades deben ser 1, 2, 3… sin empates ni huecos",
        );
    }
    validate_goals(v, &data.goals, catalog);
}

fn validate_goals(v: &mut Validation, goals: &[LevelGoal], catalog: &[LearningDomain]) {
    let mut seen = HashSet::new();
    for (i, g) in goals.iter().enumerate() {
        let path = format!("goals.{i}");
        let Some(domain) = catalog.iter().find(|d| d.id == g.domain_id) else {
            v.err(format!("{path}.domainId"), "Dominio desconocido");
            continue;
        };
        if !seen.insert((&g.domain_id, &g.skill_key)) {
            v.err(path.clone(), "Objetivo repetido");
        }
        if let Some(skill) = &g.skill_key {
            if !domain.options.iter().any(|o| &o.key == skill) {
                v.err(format!("{path}.skillKey"), "Destreza desconocida");
            }
        }
        match g.framework.as_deref() {
            Some("cefr") => {
                let cur = check_cefr(v, &path, "currentLevel", g.current_level.as_deref());
                let tgt = check_cefr(v, &path, "targetLevel", g.target_level.as_deref());
                if let (Some(c), Some(t)) = (cur, tgt) {
                    if t < c {
                        v.warn(
                            format!("{path}.targetLevel"),
                            "El objetivo es inferior al nivel actual",
                        );
                    }
                }
            }
            Some(_) => v.err(
                format!("{path}.framework"),
                "Marco de referencia no soportado",
            ),
            None => {
                if g.current_level.is_some() || g.target_level.is_some() {
                    v.err(
                        format!("{path}.framework"),
                        "Los niveles requieren un marco de referencia",
                    );
                }
            }
        }
    }
}

fn check_cefr(v: &mut Validation, path: &str, field: &str, level: Option<&str>) -> Option<usize> {
    let level = level?;
    let idx = cefr_index(level);
    if idx.is_none() {
        v.err(format!("{path}.{field}"), "Nivel CEFR no válido (A1–C2)");
    }
    idx
}

fn validate_sessions(v: &mut Validation, sessions: &[SessionPreference], step: u8) {
    let types: HashSet<_> = sessions.iter().map(|s| s.session_type).collect();
    if types.len() != SessionType::ALL.len() || sessions.len() != SessionType::ALL.len() {
        v.err(
            "sessions",
            "Debe haber una configuración por tipo de sesión",
        );
    }
    for (i, s) in sessions.iter().enumerate() {
        let path = format!("sessions.{i}");
        let ok = match s.session_type {
            SessionType::Focus => FOCUS_MINUTES.contains(&s.default_minutes),
            SessionType::Video => VIDEO_MINUTES.contains(&s.default_minutes),
            SessionType::WalkTalk => WALK_TALK_MINUTES.contains(&s.default_minutes),
        };
        if !ok {
            v.err(
                format!("{path}.defaultMinutes"),
                "Duración no permitida para este tipo de sesión",
            );
        }
        let mut days = HashSet::new();
        if s.preferred_days.iter().any(|d| *d > 6 || !days.insert(*d)) {
            v.err(format!("{path}.preferredDays"), "Días no válidos");
        }
        if s.default_activity.chars().count() > ACTIVITY_MAX {
            v.err(
                format!("{path}.defaultActivity"),
                format!("Máximo {ACTIVITY_MAX} caracteres"),
            );
        }
        let mut src = HashSet::new();
        let sources_ok = match s.session_type {
            SessionType::Video => s
                .sources
                .iter()
                .all(|x| VIDEO_SOURCES.contains(&x.as_str()) && src.insert(x)),
            _ => s.sources.is_empty(),
        };
        if !sources_ok {
            v.err(format!("{path}.sources"), "Fuentes no válidas");
        }
    }
    if step >= STEP_FORMATS && !sessions.iter().any(|s| s.enabled) {
        v.err("sessions", "Activa al menos un tipo de sesión");
    }
}

fn validate_availability(v: &mut Validation, days: &[AvailabilityDay]) {
    let set: HashSet<_> = days.iter().map(|d| d.day_of_week).collect();
    if days.len() != 7 || set.len() != 7 || set.iter().any(|d| *d > 6) {
        v.err("availability", "La disponibilidad debe cubrir los 7 días");
    }
    for (i, d) in days.iter().enumerate() {
        if d.available_minutes > AVAILABLE_MINUTES_MAX {
            v.err(
                format!("availability.{i}.availableMinutes"),
                format!("Entre 0 y {AVAILABLE_MINUTES_MAX} minutos"),
            );
        }
    }
}

fn validate_budget(v: &mut Validation, data: &ProfileData, step: u8) {
    let b = &data.budget;
    if !(1..=720).contains(&b.daily_minutes) {
        v.err("budget.dailyMinutes", "Entre 1 y 720 minutos");
    }
    if !(1..=21).contains(&b.sessions_per_week) {
        v.err("budget.sessionsPerWeek", "Entre 1 y 21 sesiones");
    }
    if !(1..=5040).contains(&b.weekly_minutes) {
        v.err("budget.weeklyMinutes", "Entre 1 y 5040 minutos");
    }
    if b.review_share_pct > 100 {
        v.err("budget.reviewSharePct", "Entre 0 y 100 %");
    }
    if !(1..=20).contains(&b.max_new_concepts) {
        v.err("budget.maxNewConcepts", "Entre 1 y 20 conceptos");
    }
    if step < STEP_BUDGET {
        return;
    }
    let allocated = allocated_minutes(&data.domain_configs);
    if allocated > b.weekly_minutes {
        v.err(
            "budget.weeklyMinutes",
            format!(
                "Los dominios suman {allocated} min/semana y el presupuesto es {} min: sobran {} min",
                b.weekly_minutes,
                allocated - b.weekly_minutes
            ),
        );
    }
    let available = weekly_availability_minutes(&data.availability);
    if b.weekly_minutes > available {
        v.warn(
            "budget.weeklyMinutes",
            format!(
                "El presupuesto semanal ({} min) supera tu disponibilidad ({available} min)",
                b.weekly_minutes
            ),
        );
    }
    let study_days = data.availability.iter().filter(|d| d.is_study_day).count() as u32;
    if b.weekly_minutes > b.daily_minutes.saturating_mul(study_days) {
        v.warn(
            "budget.weeklyMinutes",
            format!(
                "El presupuesto semanal supera {} min diarios × {study_days} días de estudio",
                b.daily_minutes
            ),
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn catalog() -> Vec<LearningDomain> {
        let opt = |id, group: &str, key: &str| DomainOption {
            id,
            group_key: group.into(),
            key: key.into(),
            label: key.into(),
            is_builtin: true,
        };
        vec![
            LearningDomain {
                id: "english".into(),
                name: "Inglés".into(),
                is_builtin: true,
                options: vec![
                    opt(1, "english_skill", "listening"),
                    opt(2, "english_skill", "speaking"),
                ],
            },
            LearningDomain {
                id: "history".into(),
                name: "Historia".into(),
                is_builtin: true,
                options: vec![opt(10, "history_period", "roman")],
            },
        ]
    }

    fn config(id: &str, rank: Option<u32>, minutes: u32) -> DomainConfig {
        DomainConfig {
            domain_id: id.into(),
            is_selected: rank.is_some(),
            priority_rank: rank,
            interest_level: 3,
            perceived_level: Some(2),
            desired_outcome: String::new(),
            weekly_minutes: minutes,
            preferred_format: SessionType::Focus,
            study_material: String::new(),
            selected_options: vec![],
        }
    }

    pub fn valid() -> ProfileData {
        ProfileData {
            profile: PersonalProfile {
                nickname: "Tito".into(),
                ui_language: "es".into(),
                preferred_time_slots: vec!["morning".into()],
            },
            domain_configs: vec![
                config("english", Some(1), 90),
                config("history", Some(2), 60),
            ],
            goals: vec![],
            availability: (0..7)
                .map(|d| AvailabilityDay {
                    day_of_week: d,
                    is_study_day: d < 5,
                    available_minutes: if d < 5 { 30 } else { 0 },
                })
                .collect(),
            sessions: vec![
                session(SessionType::Focus, 25),
                session(SessionType::Video, 30),
                session(SessionType::WalkTalk, 20),
            ],
            budget: LearningBudget {
                daily_minutes: 30,
                sessions_per_week: 5,
                weekly_minutes: 150,
                review_share_pct: 30,
                max_new_concepts: 5,
            },
        }
    }

    fn session(t: SessionType, m: u32) -> SessionPreference {
        SessionPreference {
            session_type: t,
            enabled: true,
            default_minutes: m,
            preferred_days: vec![],
            default_activity: String::new(),
            sources: vec![],
        }
    }

    fn has_error(v: &Validation, path: &str) -> bool {
        v.errors.iter().any(|e| e.path.starts_with(path))
    }

    #[test]
    fn valid_profile_passes_all_steps() {
        let v = validate(&valid(), STEP_SUMMARY, true, &catalog());
        assert!(v.is_ok(), "{:?}", v.errors);
        assert!(v.warnings.is_empty(), "{:?}", v.warnings);
    }

    #[test]
    fn nickname_is_optional_but_limited() {
        let mut d = valid();
        d.profile.nickname = "  ".into();
        assert!(validate(&d, STEP_PROFILE, false, &catalog()).is_ok());
        d.profile.nickname = "a".repeat(NICKNAME_MAX + 1);
        assert!(has_error(
            &validate(&d, STEP_PROFILE, false, &catalog()),
            "profile.nickname"
        ));
    }

    #[test]
    fn no_domain_selected_blocks_domain_step() {
        let mut d = valid();
        d.domain_configs = vec![config("english", None, 0)];
        assert!(validate(&d, STEP_PROFILE, false, &catalog()).is_ok());
        assert!(has_error(
            &validate(&d, STEP_DOMAINS, false, &catalog()),
            "domainConfigs"
        ));
    }

    #[test]
    fn ranking_must_be_contiguous_without_ties() {
        let mut d = valid();
        d.domain_configs[1].priority_rank = Some(1);
        assert!(has_error(
            &validate(&d, STEP_DOMAINS, false, &catalog()),
            "domainConfigs"
        ));
        d.domain_configs[1].priority_rank = Some(3);
        assert!(has_error(
            &validate(&d, STEP_DOMAINS, false, &catalog()),
            "domainConfigs"
        ));
        d.domain_configs[0].priority_rank = Some(2);
        d.domain_configs[1].priority_rank = Some(1);
        assert!(validate(&d, STEP_DOMAINS, false, &catalog()).is_ok());
    }

    #[test]
    fn unknown_domain_and_foreign_option_are_rejected() {
        let mut d = valid();
        d.domain_configs[0].selected_options = vec![SelectedOption {
            option_id: 10,
            importance: None,
        }];
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "domainConfigs.0.selectedOptions"
        ));
        d.domain_configs[0].domain_id = "nope".into();
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "domainConfigs.0.domainId"
        ));
    }

    #[test]
    fn focus_session_of_30_minutes_is_rejected() {
        let mut d = valid();
        d.sessions[0].default_minutes = 30;
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "sessions.0.defaultMinutes"
        ));
        d.sessions[0].default_minutes = 45;
        d.sessions[1].default_minutes = 61;
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "sessions.1.defaultMinutes"
        ));
        d.sessions[1].default_minutes = 15;
        d.sessions[2].default_minutes = 25;
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "sessions.2.defaultMinutes"
        ));
    }

    #[test]
    fn video_sources_only_on_video_sessions() {
        let mut d = valid();
        d.sessions[1].sources = vec!["youtube".into(), "talks".into()];
        assert!(validate(&d, 0, false, &catalog()).is_ok());
        d.sessions[0].sources = vec!["youtube".into()];
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "sessions.0.sources"
        ));
    }

    #[test]
    fn at_least_one_session_enabled_after_formats_step() {
        let mut d = valid();
        d.sessions.iter_mut().for_each(|s| s.enabled = false);
        assert!(validate(&d, STEP_DOMAIN_CONFIG, false, &catalog()).is_ok());
        assert!(has_error(
            &validate(&d, STEP_FORMATS, false, &catalog()),
            "sessions"
        ));
    }

    #[test]
    fn allocation_over_budget_blocks_and_reports_excess() {
        let mut d = valid();
        d.budget.weekly_minutes = 180;
        d.domain_configs[0].weekly_minutes = 180;
        d.domain_configs[1].weekly_minutes = 60;
        assert!(validate(&d, STEP_FORMATS, false, &catalog()).is_ok());
        let v = validate(&d, STEP_BUDGET, false, &catalog());
        let e = v
            .errors
            .iter()
            .find(|e| e.path == "budget.weeklyMinutes")
            .unwrap();
        assert!(e.message.contains("sobran 60 min"), "{}", e.message);
    }

    #[test]
    fn budget_over_availability_only_warns() {
        let mut d = valid();
        d.budget.weekly_minutes = 300;
        d.budget.daily_minutes = 50;
        let v = validate(&d, STEP_BUDGET, false, &catalog());
        assert!(v.is_ok(), "{:?}", v.errors);
        assert!(v
            .warnings
            .iter()
            .any(|w| w.message.contains("300 min") && w.message.contains("150 min")));
    }

    #[test]
    fn budget_ranges() {
        let mut d = valid();
        d.budget.max_new_concepts = 0;
        d.budget.review_share_pct = 101;
        let v = validate(&d, 0, false, &catalog());
        assert!(has_error(&v, "budget.maxNewConcepts"));
        assert!(has_error(&v, "budget.reviewSharePct"));
    }

    #[test]
    fn cefr_levels_are_validated_and_uneven_skills_allowed() {
        let mut d = valid();
        let goal = |skill: Option<&str>, cur: &str, tgt: Option<&str>| LevelGoal {
            domain_id: "english".into(),
            skill_key: skill.map(Into::into),
            framework: Some("cefr".into()),
            current_level: Some(cur.into()),
            target_level: tgt.map(Into::into),
        };
        d.goals = vec![
            goal(None, "B1", Some("C1")),
            goal(Some("listening"), "B2", None),
            goal(Some("speaking"), "B1", None),
        ];
        assert!(validate(&d, STEP_SUMMARY, true, &catalog()).is_ok());
        d.goals[0].current_level = Some("D1".into());
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "goals.0.currentLevel"
        ));
        d.goals[0].current_level = Some("B1".into());
        d.goals[1].skill_key = Some("juggling".into());
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "goals.1.skillKey"
        ));
    }

    #[test]
    fn target_below_current_warns_but_allows() {
        let mut d = valid();
        d.goals = vec![LevelGoal {
            domain_id: "english".into(),
            skill_key: None,
            framework: Some("cefr".into()),
            current_level: Some("C1".into()),
            target_level: Some("B2".into()),
        }];
        let v = validate(&d, STEP_SUMMARY, true, &catalog());
        assert!(v.is_ok());
        assert_eq!(v.warnings.len(), 1);
    }

    #[test]
    fn availability_needs_seven_days_in_range() {
        let mut d = valid();
        d.availability[0].available_minutes = 721;
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "availability.0"
        ));
        d.availability.pop();
        assert!(has_error(
            &validate(&d, 0, false, &catalog()),
            "availability"
        ));
    }

    #[test]
    fn huge_values_do_not_overflow() {
        let mut d = valid();
        d.budget.daily_minutes = u32::MAX;
        d.budget.weekly_minutes = u32::MAX;
        d.availability.iter_mut().for_each(|a| {
            a.is_study_day = true;
            a.available_minutes = u32::MAX;
        });
        d.domain_configs
            .iter_mut()
            .for_each(|c| c.weekly_minutes = u32::MAX);
        let v = validate(&d, STEP_SUMMARY, true, &catalog());
        assert!(has_error(&v, "budget.dailyMinutes"));
        assert!(has_error(&v, "availability.0"));
    }

    #[test]
    fn control_and_bidi_characters_are_rejected() {
        let mut d = valid();
        d.profile.nickname = "Ti\u{202E}to".into();
        assert!(has_error(
            &validate(&d, STEP_PROFILE, false, &catalog()),
            "profile.nickname"
        ));
        assert!(!has_unsafe_chars("línea\nnueva"));
    }

    #[test]
    fn cannot_complete_before_last_step() {
        assert!(has_error(
            &validate(&valid(), STEP_BUDGET, true, &catalog()),
            "complete"
        ));
    }
}
