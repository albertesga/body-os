//! Goal templates: starting points the user adds or customises. Nothing is created from them
//! without an action of the user. The amounts are product conventions, not evidence.
use serde::Serialize;
use ts_rs::TS;

use super::goals::MeasureKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/", rename = "GoalTemplate")]
pub struct Template {
    pub key: String,
    pub domain_id: String,
    pub title: String,
    pub unit: String,
    pub target_value: i64,
    pub measure_kind: MeasureKind,
    pub card_type_key: Option<String>,
    pub min_status: Option<String>,
    pub skill_key: Option<String>,
    pub method_key: Option<String>,
    /// Topic (with its subtopics) the goal is limited to.
    pub topic_id: Option<i64>,
    /// Active goal already created from it.
    pub active_goal_id: Option<i64>,
}

/// How a template measures itself.
#[derive(Clone, Copy)]
enum By {
    /// Cards of a type (or any) that reach a status.
    Status(Option<&'static str>, &'static str),
    /// New cards of a type (or any).
    Created(Option<&'static str>),
    /// Successful practices of a skill.
    Skill(&'static str),
    /// Successful practices of a method.
    Method(&'static str),
    Checks,
}

type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i64,
    By,
);

const TEMPLATES: &[Row] = &[
    (
        "en_50_cards",
        "english",
        "Recordar 50 tarjetas de inglés",
        "tarjetas",
        50,
        By::Status(None, "retrieved"),
    ),
    (
        "en_10_phrasals",
        "english",
        "Recordar 10 phrasal verbs",
        "phrasal verbs",
        10,
        By::Status(Some("phrasal_verb"), "retrieved"),
    ),
    (
        "en_6_idioms",
        "english",
        "Usar 6 modismos",
        "modismos",
        6,
        By::Status(Some("idiom"), "applied"),
    ),
    (
        "en_10_mistakes",
        "english",
        "Recordar 10 errores comunes",
        "errores",
        10,
        By::Status(Some("common_mistake"), "retrieved"),
    ),
    (
        "en_10_talks",
        "english",
        "Hablar en inglés 10 veces",
        "prácticas correctas",
        10,
        By::Skill("speaking"),
    ),
    (
        "en_3_stories",
        "english",
        "Contar 3 historias en inglés",
        "historias",
        3,
        By::Method("en_task_repetition"),
    ),
    (
        "en_100_expressions",
        "english",
        "Aprender 100 expresiones",
        "expresiones",
        100,
        By::Status(Some("expression"), "consolidated"),
    ),
    (
        "en_explain_5min",
        "english",
        "Dar una explicación de 5 minutos en inglés",
        "explicaciones",
        1,
        By::Checks,
    ),
    (
        "en_fluency_task",
        "english",
        "Mejorar la fluidez oral en una tarea elegida",
        "prácticas correctas",
        5,
        By::Skill("speaking"),
    ),
    (
        "hi_40_events",
        "history",
        "Recordar 40 acontecimientos",
        "acontecimientos",
        40,
        By::Status(Some("event"), "retrieved"),
    ),
    (
        "hi_15_people",
        "history",
        "Recordar a 15 personajes",
        "personajes",
        15,
        By::Status(Some("person"), "retrieved"),
    ),
    (
        "hi_5_sources",
        "history",
        "Analizar 5 fuentes",
        "análisis correctos",
        5,
        By::Skill("source_analysis"),
    ),
    (
        "hi_20_concepts",
        "history",
        "Consolidar 20 conceptos históricos",
        "conceptos consolidados",
        20,
        By::Status(Some("concept"), "consolidated"),
    ),
    (
        "hi_20_events",
        "history",
        "Explicar 20 acontecimientos históricos",
        "acontecimientos",
        20,
        By::Status(Some("event"), "applied"),
    ),
    (
        "hi_timeline",
        "history",
        "Construir una cronología de un periodo",
        "cronologías",
        1,
        By::Checks,
    ),
    (
        "rh_8_fallacies",
        "rhetoric",
        "Reconocer y recordar 8 falacias",
        "falacias",
        8,
        By::Status(Some("fallacy"), "retrieved"),
    ),
    (
        "rh_20_devices",
        "rhetoric",
        "Recordar 20 recursos persuasivos",
        "recursos",
        20,
        By::Status(Some("persuasive_device"), "retrieved"),
    ),
    (
        "rh_5_talks",
        "rhetoric",
        "Hablar un minuto 5 veces",
        "prácticas correctas",
        5,
        By::Skill("speaking"),
    ),
    (
        "rh_3min_argument",
        "rhetoric",
        "Pronunciar un argumento de 3 minutos",
        "argumentos",
        1,
        By::Checks,
    ),
    (
        "rh_5_speeches",
        "rhetoric",
        "Analizar cinco discursos",
        "discursos",
        5,
        By::Status(Some("speech"), "understanding"),
    ),
    (
        "rh_structured_arg",
        "rhetoric",
        "Construir un argumento estructurado",
        "prácticas correctas",
        3,
        By::Skill("argument_building"),
    ),
    (
        "hu_15_techniques",
        "humor",
        "Recordar 15 técnicas de humor",
        "técnicas",
        15,
        By::Status(Some("technique"), "retrieved"),
    ),
    (
        "hu_5_techniques_used",
        "humor",
        "Usar 5 técnicas en situaciones reales",
        "técnicas usadas",
        5,
        By::Status(Some("technique"), "applied"),
    ),
    (
        "hu_10_punchlines",
        "humor",
        "Escribir remates 10 veces",
        "prácticas correctas",
        10,
        By::Method("ge_example_generation"),
    ),
    (
        "hu_3_anecdotes",
        "humor",
        "Contar 3 anécdotas",
        "anécdotas",
        3,
        By::Skill("storytelling"),
    ),
    (
        "hu_30_observations",
        "humor",
        "Crear 30 observaciones originales",
        "observaciones",
        30,
        By::Created(Some("observation")),
    ),
    (
        "hu_10_premises",
        "humor",
        "Desarrollar diez premisas originales",
        "premisas",
        10,
        By::Created(Some("premise")),
    ),
    (
        "hu_notebook",
        "humor",
        "Montar un cuaderno de comedia personal",
        "entradas",
        20,
        By::Created(None),
    ),
    (
        "ec_40_ideas",
        "core-economics",
        "Recordar 40 ideas de economía",
        "ideas",
        40,
        By::Status(None, "retrieved"),
    ),
    (
        "ec_15_applied",
        "core-economics",
        "Usar 15 ideas de economía",
        "ideas",
        15,
        By::Status(None, "applied"),
    ),
    (
        "ec_explain",
        "core-economics",
        "Explicar 5 noticias de economía con tus palabras",
        "noticias",
        5,
        By::Checks,
    ),
    (
        "sc_40_ideas",
        "core-science",
        "Recordar 40 ideas de ciencia",
        "ideas",
        40,
        By::Status(None, "retrieved"),
    ),
    (
        "sc_15_applied",
        "core-science",
        "Usar 15 ideas de ciencia",
        "ideas",
        15,
        By::Status(None, "applied"),
    ),
    (
        "sc_explain",
        "core-science",
        "Explicar 5 fenómenos de la vida diaria",
        "fenómenos",
        5,
        By::Checks,
    ),
    (
        "ph_40_ideas",
        "core-philosophy",
        "Recordar 40 ideas de filosofía",
        "ideas",
        40,
        By::Status(None, "retrieved"),
    ),
    (
        "ph_15_applied",
        "core-philosophy",
        "Usar 15 ideas de filosofía",
        "ideas",
        15,
        By::Status(None, "applied"),
    ),
    (
        "ph_explain",
        "core-philosophy",
        "Defender por escrito 5 posturas filosóficas",
        "textos",
        5,
        By::Checks,
    ),
    (
        "mp_8_songs",
        "core-music-production",
        "Terminar 8 canciones",
        "canciones",
        8,
        By::Checks,
    ),
    (
        "mp_60_ideas",
        "core-music-production",
        "Recordar 60 ideas de producción",
        "ideas",
        60,
        By::Status(None, "retrieved"),
    ),
    (
        "mp_20_applied",
        "core-music-production",
        "Usar 20 ideas de producción",
        "ideas",
        20,
        By::Status(None, "applied"),
    ),
];

pub fn templates(domain_id: Option<&str>) -> Vec<Template> {
    TEMPLATES
        .iter()
        .filter(|r| domain_id.is_none_or(|d| r.1 == d))
        .map(|(key, domain, title, unit, target, by)| {
            let own = |s: &str| Some(s.to_string());
            let mut t = Template {
                key: key.to_string(),
                domain_id: domain.to_string(),
                title: title.to_string(),
                unit: unit.to_string(),
                target_value: *target,
                measure_kind: MeasureKind::ManualChecks,
                card_type_key: None,
                min_status: None,
                skill_key: None,
                method_key: None,
                topic_id: None,
                active_goal_id: None,
            };
            match by {
                By::Status(ty, status) => {
                    t.measure_kind = MeasureKind::CardsStatus;
                    t.card_type_key = ty.map(String::from);
                    t.min_status = own(status);
                }
                By::Created(ty) => {
                    t.measure_kind = MeasureKind::CardsCreated;
                    t.card_type_key = ty.map(String::from);
                }
                By::Skill(k) => {
                    t.measure_kind = MeasureKind::PracticeSuccesses;
                    t.skill_key = own(k);
                }
                By::Method(k) => {
                    t.measure_kind = MeasureKind::PracticeSuccesses;
                    t.method_key = own(k);
                }
                By::Checks => {}
            }
            t
        })
        .collect()
}

/// Remember every card of a part of the path. `era` = a whole period of history.
pub fn topic_template(
    domain_id: &str,
    topic_id: i64,
    name: &str,
    cards: i64,
    era: bool,
) -> Template {
    // Path topics are numbered: "02 · Verbos base".
    let name = name
        .split_once(" · ")
        .filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        .map_or(name, |x| x.1);
    Template {
        key: format!("topic_{topic_id}"),
        domain_id: domain_id.to_string(),
        title: if era {
            format!("Recordar toda la época «{name}»")
        } else {
            format!("Recordar todo el tema «{name}»")
        },
        unit: "tarjetas".into(),
        target_value: cards,
        measure_kind: MeasureKind::CardsStatus,
        card_type_key: None,
        min_status: Some("retrieved".into()),
        skill_key: None,
        method_key: None,
        topic_id: Some(topic_id),
        active_goal_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn templates_cover_each_domain() {
        for d in ["english", "history", "rhetoric", "humor"] {
            assert!(templates(Some(d)).len() >= 6, "{d}");
            assert!(templates(Some(d)).iter().all(|t| t.domain_id == d));
        }
        for d in [
            "core-economics",
            "core-science",
            "core-philosophy",
            "core-music-production",
        ] {
            assert_eq!(templates(Some(d)).len(), 3, "{d}");
        }
        let all = templates(None);
        assert_eq!(all.len(), 40);
        let keys: BTreeSet<_> = all.iter().map(|t| &t.key).collect();
        let titles: BTreeSet<_> = all.iter().map(|t| &t.title).collect();
        assert_eq!((keys.len(), titles.len()), (40, 40));
    }

    #[test]
    fn topic_template_drops_the_path_number() {
        let t = topic_template("english", 7, "02 · Verbos base", 10, false);
        assert_eq!(t.title, "Recordar todo el tema «Verbos base»");
        assert_eq!((t.target_value, t.topic_id), (10, Some(7)));
        let t = topic_template("history", 3, "03 · Roma", 12, true);
        assert_eq!(t.title, "Recordar toda la época «Roma»");
        assert_eq!(
            topic_template("history", 3, "Bizancio", 4, false).title,
            "Recordar todo el tema «Bizancio»"
        );
    }
}
