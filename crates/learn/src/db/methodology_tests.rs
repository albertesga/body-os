use super::*;
use crate::db;
use crate::domain::methodology::{AssessmentKind, EvidenceStrength, Verification};

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

#[test]
fn seeded_registry_is_valid() {
    let conn = fresh();
    let reg = load_valid_registry(&conn).unwrap();
    assert_eq!(reg.engines.len(), 5);
    assert!(reg.methods.len() >= 40);
    assert_eq!(reg.techniques.len(), 8);
    assert_eq!(reg.components.len(), 9);
}

#[test]
fn four_engines_with_disjoint_methods() {
    let conn = fresh();
    let reg = load_registry(&conn).unwrap();
    for domain in ["english", "history", "rhetoric", "humor"] {
        let e = engine_for_domain(&reg, domain).unwrap();
        assert_eq!(e.domain_id.as_deref(), Some(domain));
        assert!(reg.methods.iter().filter(|m| m.engine_id == e.id).count() >= 8);
    }
    let keys: Vec<&str> = reg.methods.iter().map(|m| m.key.as_str()).collect();
    let unique: BTreeSet<&str> = keys.iter().copied().collect();
    assert_eq!(keys.len(), unique.len());
    // Labels are not reused across domain engines either.
    let mut by_label: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for m in reg.methods.iter().filter(|m| m.engine_id != GENERIC_ENGINE) {
        by_label
            .entry(m.label.as_str())
            .or_default()
            .insert(m.engine_id.as_str());
    }
    assert!(by_label.values().all(|s| s.len() == 1));
}

#[test]
fn history_and_humor_methods_from_spec() {
    let conn = fresh();
    let h = registry_for_domain(&conn, "history").unwrap();
    let keys: BTreeSet<&str> = h.methods.iter().map(|m| m.method.key.as_str()).collect();
    for k in [
        "hi_timeline",
        "hi_cause_consequence",
        "hi_contextualization",
        "hi_source_analysis",
        "hi_corroboration",
        "hi_explanation",
        "hi_comparison",
        "hi_significance",
    ] {
        assert!(keys.contains(k), "{k}");
    }
    let u = registry_for_domain(&conn, "humor").unwrap();
    let hk: BTreeSet<&str> = u.methods.iter().map(|m| m.method.key.as_str()).collect();
    for k in [
        "hu_observation_log",
        "hu_punchlines",
        "hu_incongruity",
        "hu_misdirection",
        "hu_exaggeration",
        "hu_contrast",
        "hu_rule_of_three",
        "hu_callback",
        "hu_improv",
        "hu_storytelling",
    ] {
        assert!(hk.contains(k), "{k}");
    }
    assert!(keys.is_disjoint(&hk));
}

#[test]
fn meaning_recall_declares_retrieval_not_interleaving() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "english").unwrap();
    let m = &r
        .methods
        .iter()
        .find(|m| m.method.key == "en_meaning_recall")
        .unwrap()
        .method;
    assert!(m.techniques.contains(&"retrieval".to_string()));
    assert!(!m.techniques.contains(&"interleaving".to_string()));
    assert!(m.review_compatible);
    // Some core technique is not used by every method.
    let all = load_registry(&conn).unwrap();
    assert!(all
        .techniques
        .iter()
        .any(|t| !all.methods.iter().all(|m| m.techniques.contains(&t.key))));
}

#[test]
fn meaning_and_form_recall_use_separate_dimensions_and_cite_webb() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "english").unwrap();
    let get = |k: &str| {
        r.methods
            .iter()
            .find(|m| m.method.key == k)
            .unwrap()
            .method
            .clone()
    };
    let meaning = get("en_meaning_recall");
    let form = get("en_form_recall");
    assert_eq!(meaning.dimension_key, "en_receptive");
    assert_eq!(form.dimension_key, "en_productive");
    for m in [&meaning, &form] {
        assert!(m.references.iter().any(|l| l.reference_id == "WEBB-2020"));
    }
    let dims: BTreeSet<&str> = r.dimensions.iter().map(|d| d.key.as_str()).collect();
    for d in [
        "en_receptive",
        "en_productive",
        "en_written",
        "en_oral",
        "en_pronunciation",
        "en_listening",
    ] {
        assert!(dims.contains(d));
    }
}

#[test]
fn english_engine_never_assigns_cefr_levels() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "english").unwrap();
    let cefr = r
        .assessments
        .iter()
        .find(|a| a.key == "en_cefr_reference")
        .unwrap();
    assert_eq!(cefr.kind, AssessmentKind::ReferenceScales);
    let keys: Vec<&str> = cefr.criteria.iter().map(|c| c.key.as_str()).collect();
    for k in [
        "vocabulary_range",
        "spoken_interaction",
        "spoken_production",
        "fluency",
        "phonological_control",
        "sound_articulation",
        "prosody",
        "mediation",
    ] {
        assert!(keys.contains(&k));
    }
    let levels = ["A1", "A2", "B1", "B2", "C1", "C2"];
    for a in &r.assessments {
        for c in &a.criteria {
            assert!(!levels.iter().any(|l| c.label.contains(l)));
        }
    }
    let pron = r
        .assessments
        .iter()
        .find(|a| a.key == "en_pronunciation_rubric")
        .unwrap();
    assert!(pron.description.contains("inteligibilidad"));
    assert!(r.references.iter().any(|x| x.id == "COE-PHONOLOGY"));
}

#[test]
fn rhetoric_separates_theory_and_performance_and_uses_toulmin() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "rhetoric").unwrap();
    let dims: Vec<&str> = r.dimensions.iter().map(|d| d.key.as_str()).collect();
    assert!(dims.contains(&"rh_theory"));
    assert!(dims.contains(&"rh_written") && dims.contains(&"rh_oral"));
    let build = r
        .methods
        .iter()
        .find(|m| m.method.key == "rh_build_argument")
        .unwrap();
    let fields: Vec<&str> = build
        .method
        .params
        .fields
        .iter()
        .map(|f| f.key.as_str())
        .collect();
    assert_eq!(
        fields,
        [
            "claim",
            "data",
            "warrant",
            "backing",
            "qualifier",
            "rebuttal"
        ]
    );
}

#[test]
fn humor_assessment_does_not_count_laughs_and_hcs_is_inspiration_only() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "humor").unwrap();
    let m = r
        .methods
        .iter()
        .find(|m| m.method.key == "hu_punchlines")
        .unwrap();
    let a = r
        .assessments
        .iter()
        .find(|a| a.key == m.method.assessment_key)
        .unwrap();
    let keys: Vec<&str> = a.criteria.iter().map(|c| c.key.as_str()).collect();
    assert!(
        keys.contains(&"count") && keys.contains(&"technique") && keys.contains(&"appropriate")
    );
    for a in &r.assessments {
        for c in &a.criteria {
            assert!(!c.label.to_lowercase().contains("risa"), "{}", c.label);
        }
    }
    let hcs = r
        .references
        .iter()
        .find(|x| x.id == "ROSENBERG-2026")
        .unwrap();
    assert!(hcs.population.contains("623"));
    assert!(hcs.notes.contains("no se reproducen ítems"));
    let e = &r.engine;
    assert!(e.portfolio_card_types.contains(&"observation".to_string()));
}

#[test]
fn history_interpretations_must_be_attributed() {
    let conn = fresh();
    let r = registry_for_domain(&conn, "history").unwrap();
    let cmp = r
        .methods
        .iter()
        .find(|m| m.method.key == "hi_comparison")
        .unwrap();
    assert!(cmp.method.implementation_notes.contains("atribuye"));
    assert!(cmp.method.implementation_notes.contains("en disputa"));
    let src = r
        .methods
        .iter()
        .find(|m| m.method.key == "hi_source_analysis")
        .unwrap();
    let f: Vec<&str> = src
        .method
        .params
        .fields
        .iter()
        .map(|f| f.key.as_str())
        .collect();
    assert_eq!(
        f,
        [
            "author",
            "date",
            "audience",
            "purpose",
            "context",
            "limitations"
        ]
    );
}

#[test]
fn school_age_evidence_is_flagged() {
    let conn = fresh();
    let reg = load_registry(&conn).unwrap();
    let mut seen = 0;
    for m in &reg.methods {
        if m.references
            .iter()
            .any(|l| l.reference_id == "RUITENBURG-2026" || l.reference_id == "GRAHAM-2026")
        {
            seen += 1;
            assert!(m.population_limitations.contains("escolar"), "{}", m.key);
        }
    }
    assert!(seen >= 3);
}

#[test]
fn methods_without_references_state_limited_evidence() {
    let conn = fresh();
    let reg = load_registry(&conn).unwrap();
    let without: Vec<_> = reg
        .methods
        .iter()
        .filter(|m| m.references.is_empty())
        .collect();
    assert!(!without.is_empty());
    for m in without {
        assert!(matches!(
            m.evidence_strength,
            EvidenceStrength::PracticalHeuristic | EvidenceStrength::Experimental
        ));
        assert!(!m.evidence_statement.is_empty());
    }
}

#[test]
fn metadata_only_references_show_no_figures() {
    let conn = fresh();
    let refs = list_references(&conn).unwrap();
    let felsman = refs.iter().find(|r| r.id == "FELSMAN-2026").unwrap();
    assert_eq!(felsman.verification, Verification::MetadataOnly);
    assert!(!felsman.summary.contains("43"));
    for id in [
        "ZHANG-2025",
        "ABDI-TABARI-2025",
        "RUCH-MCGHEE-2014",
        "GRAHAM-2026",
    ] {
        let r = refs.iter().find(|r| r.id == id).unwrap();
        assert_eq!(r.verification, Verification::MetadataOnly, "{id}");
    }
}

#[test]
fn custom_domain_gets_generic_engine() {
    let mut conn = fresh();
    let d = crate::db::profile::create_custom_domain(&mut conn, "Jardinería").unwrap();
    let r = registry_for_domain(&conn, &d.id).unwrap();
    assert!(r.is_generic);
    assert!(r.core_methods.is_empty());
    let keys: BTreeSet<&str> = r.methods.iter().map(|m| m.method.key.as_str()).collect();
    for k in [
        "ge_recall",
        "ge_self_explanation",
        "ge_elaboration",
        "ge_example_generation",
        "ge_application",
    ] {
        assert!(keys.contains(k));
    }
    // Domain engines also expose the shared core methods.
    let en = registry_for_domain(&conn, "english").unwrap();
    assert!(!en.is_generic);
    assert_eq!(en.core_methods.len(), 5);
}

#[test]
fn unknown_domain_is_not_found() {
    let conn = fresh();
    assert_eq!(
        registry_for_domain(&conn, "nope").unwrap_err().kind(),
        "notFound"
    );
}

#[test]
fn new_card_types_and_toulmin_fields() {
    let conn = fresh();
    let types = crate::db::knowledge::list_card_types(&conn, Some("rhetoric")).unwrap();
    for k in ["claim", "evidence", "warrant", "counterargument"] {
        assert!(types.iter().any(|t| t.key == k), "{k}");
    }
    let arg = types.iter().find(|t| t.key == "argument").unwrap();
    let keys: Vec<&str> = arg.fields.iter().map(|f| f.key.as_str()).collect();
    assert!(keys.contains(&"purpose"));
    for k in [
        "toulmin_claim",
        "toulmin_data",
        "toulmin_warrant",
        "toulmin_backing",
        "toulmin_qualifier",
        "toulmin_rebuttal",
    ] {
        assert!(keys.contains(&k));
    }
    let hist = crate::db::knowledge::list_card_types(&conn, Some("history")).unwrap();
    assert!(hist.iter().any(|t| t.key == "period"));
}

#[test]
fn argument_cards_from_phase_two_keep_their_values() {
    // Apply migrations up to 0007, create an argument, then migrate to the latest.
    use rusqlite_migration::{Migrations, M};
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    let srcs = crate::db::migrations::sources();
    Migrations::new(srcs[..7].iter().map(|s| M::up(s)).collect())
        .to_latest(&mut conn)
        .unwrap();
    conn.execute(
        "INSERT INTO knowledge_item (domain_id, card_type_id, title, type_fields_json)
         SELECT 'rhetoric', id, 'Pena de muerte', '{\"purpose\":\"Persuadir\"}'
         FROM knowledge_card_type WHERE domain_id = 'rhetoric' AND key = 'argument'",
        [],
    )
    .unwrap();
    crate::db::migrations::migrations()
        .to_latest(&mut conn)
        .unwrap();
    let v: String = conn
        .query_row(
            "SELECT type_fields_json FROM knowledge_item WHERE title = 'Pena de muerte'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(v.contains("Persuadir"));
    load_valid_registry(&conn).unwrap();
}

#[test]
fn registry_rows_cannot_be_deleted() {
    let conn = fresh();
    assert!(conn
        .execute("DELETE FROM practice_method WHERE key = 'ge_recall'", [])
        .is_err());
    assert!(conn
        .execute("DELETE FROM evidence_reference WHERE id = 'WEBB-2020'", [])
        .is_err());
}
