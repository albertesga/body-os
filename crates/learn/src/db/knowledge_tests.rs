use serde_json::json;

use super::*;
use crate::db::{self, DB_FILE_NAME};

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn type_id(conn: &Connection, domain: Option<&str>, key: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM knowledge_card_type WHERE domain_id IS ?1 AND key = ?2",
        params![domain, key],
        |r| r.get(0),
    )
    .unwrap()
}

fn input(conn: &Connection, title: &str, domain: &str, key: &str) -> ItemInput {
    ItemInput {
        title: title.into(),
        domain_id: domain.into(),
        card_type_id: type_id(conn, Some(domain), key),
        ..Default::default()
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn src(kind: SourceKind, title: &str) -> SourceInput {
    SourceInput {
        kind,
        title: title.into(),
        author: String::new(),
        url: String::new(),
        publisher: String::new(),
        published_on: String::new(),
        reliability_notes: String::new(),
    }
}

fn cite(new_source: SourceInput) -> CitationInput {
    CitationInput {
        id: None,
        source_id: None,
        new_source: Some(new_source),
        page: String::new(),
        timestamp_seconds: None,
        excerpt: String::new(),
        captured_at: None,
        notes: String::new(),
        excerpt_id: None,
        timestamp_id: None,
    }
}

#[test]
fn seeded_card_types_cover_every_domain() {
    let conn = fresh();
    let all = list_card_types(&conn, None).unwrap();
    let count_for = |d: Option<&str>| all.iter().filter(|t| t.domain_id.as_deref() == d).count();
    assert_eq!(count_for(None), 3);
    assert_eq!(count_for(Some("english")), 10);
    // Phase 3 (0009) adds "period" to History and claim/evidence/warrant/counterargument to Rhetoric.
    assert_eq!(count_for(Some("history")), 11);
    assert_eq!(count_for(Some("rhetoric")), 11);
    assert_eq!(count_for(Some("humor")), 9);
    let english = list_card_types(&conn, Some("english")).unwrap();
    assert_eq!(english.len(), 13); // own + generic
    let idiom = english.iter().find(|t| t.key == "idiom").unwrap();
    let keys: Vec<_> = idiom.fields.iter().map(|f| f.key.as_str()).collect();
    for k in [
        "english_text",
        "spanish_meaning",
        "collocations",
        "pronunciation",
        "audio_ref",
        "register",
        "similar_expressions",
    ] {
        assert!(keys.contains(&k), "{k}");
    }
    let event = list_card_types(&conn, Some("history"))
        .unwrap()
        .into_iter()
        .find(|t| t.key == "event")
        .unwrap();
    assert!(event
        .fields
        .iter()
        .any(|f| f.kind == FieldKind::HistoricalDate));
}

#[test]
fn minimal_card_is_captured_with_uid_and_version_1() {
    let mut conn = fresh();
    let d = {
        let i = input(&conn, "Hindsight bias", "rhetoric", "fallacy");
        create_item(&mut conn, &i)
    }
    .unwrap();
    assert_eq!(d.status, KnowledgeStatus::Captured);
    assert_eq!(d.uid.len(), 32);
    assert_eq!(d.current_version, 1);
    assert_eq!(list_versions(&conn, d.id).unwrap().len(), 1);
    assert_eq!(
        list_status_history(&conn, d.id).unwrap()[0].to_status,
        "captured"
    );
}

#[test]
fn full_english_card_round_trip() {
    let mut conn = fresh();
    let mut i = input(&conn, "Break the ice", "english", "idiom");
    i.tags = vec!["Social".into(), "social ".into(), "work".into()];
    i.type_fields = json!({"spanish_meaning": "romper el hielo", "register": "informal", "collocations": ["break the ice with"]})
        .as_object()
        .unwrap()
        .clone();
    i.examples = vec![
        ExampleInput {
            id: None,
            kind: ExampleKind::Sentence,
            text: "He told a joke to break the ice.".into(),
            translation: "Contó un chiste…".into(),
        },
        ExampleInput {
            id: None,
            kind: ExampleKind::Own,
            text: "Mi ejemplo".into(),
            translation: String::new(),
        },
    ];
    i.questions = vec![QuestionInput {
        id: None,
        kind: QuestionKind::Question,
        prompt: "¿Qué significa?".into(),
        answer: "Romper el hielo".into(),
    }];
    let mut book = src(SourceKind::Book, "SPQR");
    book.author = "Mary Beard".into();
    let mut c = cite(book);
    c.page = "112".into();
    c.excerpt = "fragmento".into();
    i.citations = vec![c];
    let d = create_item(&mut conn, &i).unwrap();
    assert_eq!(
        d.content.tags,
        vec!["Social".to_string(), "work".to_string()]
    );
    assert_eq!(d.content.examples.len(), 2);
    assert_eq!(d.content.type_fields["register"], "informal");
    assert_eq!(d.citations[0].source.author, "Mary Beard");
    assert_eq!(d.citations[0].page, "112");
}

#[test]
fn invalid_cards_are_rejected_with_paths() {
    let mut conn = fresh();
    let mut i = input(&conn, "x", "english", "idiom");
    i.difficulty = Some(7);
    let err = create_item(&mut conn, &i).unwrap_err();
    assert_eq!(err.kind(), "validation");
    let mut i = input(&conn, "x", "english", "idiom");
    i.domain_id = "history".into();
    assert!(create_item(&mut conn, &i).is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 0);
}

#[test]
fn edit_creates_version_and_keeps_previous() {
    let mut conn = fresh();
    let mut i = input(&conn, "Ethos", "rhetoric", "technique");
    i.short_definition = "Credibilidad".into();
    let d = create_item(&mut conn, &i).unwrap();
    let mut edited = d.content.clone();
    edited.short_definition = "Credibilidad del orador".into();
    let d2 = update_item(&mut conn, d.id, 1, &edited).unwrap();
    assert_eq!(d2.current_version, 2);
    let v1 = get_version(&conn, d.id, 1).unwrap();
    assert_eq!(v1.payload.content.short_definition, "Credibilidad");
    assert_eq!(
        get_version(&conn, d.id, 2)
            .unwrap()
            .payload
            .content
            .short_definition,
        "Credibilidad del orador"
    );
}

#[test]
fn stale_edit_is_a_conflict() {
    let mut conn = fresh();
    let d = {
        let i = input(&conn, "Logos", "rhetoric", "technique");
        create_item(&mut conn, &i)
    }
    .unwrap();
    update_item(&mut conn, d.id, 1, &d.content).unwrap();
    let err = update_item(&mut conn, d.id, 1, &d.content).unwrap_err();
    assert_eq!(err.kind(), "conflict");
}

#[test]
fn restore_creates_new_version_without_touching_old_ones() {
    let mut conn = fresh();
    let mut i = input(&conn, "Pathos", "rhetoric", "technique");
    i.notes = "v1".into();
    let d = create_item(&mut conn, &i).unwrap();
    let mut c = d.content.clone();
    c.notes = "v2".into();
    update_item(&mut conn, d.id, 1, &c).unwrap();
    c.notes = "v3".into();
    update_item(&mut conn, d.id, 2, &c).unwrap();
    let r = restore_version(&mut conn, d.id, 1, 3).unwrap();
    assert_eq!(r.current_version, 4);
    assert_eq!(r.content.notes, "v1");
    let versions = list_versions(&conn, d.id).unwrap();
    assert_eq!(versions[0].change_kind, "restore");
    assert_eq!(
        get_version(&conn, d.id, 3).unwrap().payload.content.notes,
        "v3"
    );
}

#[test]
fn removed_examples_and_citations_are_archived_not_deleted() {
    let mut conn = fresh();
    let mut i = input(&conn, "Strawman", "rhetoric", "fallacy");
    i.examples = vec![ExampleInput {
        id: None,
        kind: ExampleKind::Counterexample,
        text: "Contra".into(),
        translation: String::new(),
    }];
    i.citations = vec![cite(src(SourceKind::Website, "Wiki"))];
    let d = create_item(&mut conn, &i).unwrap();
    let mut c = d.content.clone();
    c.examples.clear();
    c.citations.clear();
    let d2 = update_item(&mut conn, d.id, 1, &c).unwrap();
    assert!(d2.citations.is_empty());
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_example WHERE archived_at IS NOT NULL"
        ),
        1
    );
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_item_source WHERE removed_at IS NOT NULL"
        ),
        1
    );
    assert_eq!(list_sources(&conn, Some("wiki"), 10).unwrap().len(), 1);
    // The removed citation still appears in version 1.
    assert_eq!(
        get_version(&conn, d.id, 1).unwrap().payload.citations.len(),
        1
    );
}

#[test]
fn source_is_reusable_and_video_timestamp_stored() {
    let mut conn = fresh();
    let mut i = input(&conn, "A", "history", "event");
    let mut v = cite(src(SourceKind::Video, "Documental"));
    v.timestamp_seconds = Some(750);
    i.citations = vec![v];
    let a = create_item(&mut conn, &i).unwrap();
    let sid = a.citations[0].source.id;
    let mut j = input(&conn, "B", "history", "person");
    j.citations = vec![CitationInput {
        source_id: Some(sid),
        new_source: None,
        ..cite(src(SourceKind::Other, "x"))
    }];
    let b = create_item(&mut conn, &j).unwrap();
    assert_eq!(b.citations[0].source.id, sid);
    assert_eq!(a.citations[0].timestamp_seconds, Some(750));
}

#[test]
fn relations_are_bidirectional() {
    let mut conn = fresh();
    let a = {
        let i = input(&conn, "Break the ice", "english", "idiom");
        create_item(&mut conn, &i)
    }
    .unwrap();
    let mut j = input(&conn, "Small talk", "english", "expression");
    j.related_item_ids = vec![a.id];
    let b = create_item(&mut conn, &j).unwrap();
    assert_eq!(b.related[0].id, a.id);
    assert_eq!(get_item(&conn, a.id).unwrap().related[0].id, b.id);
    let mut self_rel = b.content.clone();
    self_rel.related_item_ids = vec![b.id];
    assert!(update_item(&mut conn, b.id, 1, &self_rel).is_err());
}

#[test]
fn history_cannot_be_deleted_or_rewritten() {
    let mut conn = fresh();
    let d = {
        let i = input(&conn, "Maratón", "history", "event");
        create_item(&mut conn, &i)
    }
    .unwrap();
    record_application(
        &mut conn,
        &ApplicationInput {
            item_id: d.id,
            kind: "writing".into(),
            description: "Ensayo".into(),
            occurred_on: "2026-12-01".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    record_evidence(
        &mut conn,
        &EvidenceInput {
            item_id: d.id,
            kind: "practice".into(),
            outcome: None,
            notes: String::new(),
            occurred_at: "2026-12-01".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    for sql in [
        "DELETE FROM knowledge_item",
        "DELETE FROM knowledge_item_version",
        "UPDATE knowledge_item_version SET payload_json = '{}'",
        "DELETE FROM knowledge_evidence",
        "UPDATE knowledge_evidence SET notes = 'x'",
        "DELETE FROM knowledge_application",
        "UPDATE knowledge_application SET description = 'x'",
        "DELETE FROM knowledge_status_history",
        "DELETE FROM knowledge_card_type",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} should fail");
    }
}

#[test]
fn status_requires_evidence_and_regresses_on_failure() {
    let mut conn = fresh();
    let d = {
        let i = input(&conn, "Steelmanning", "rhetoric", "technique");
        create_item(&mut conn, &i)
    }
    .unwrap();
    let err = change_status(&mut conn, d.id, KnowledgeStatus::Consolidated, "").unwrap_err();
    assert_eq!(err.kind(), "validation");
    assert_eq!(err.to_string(), "Falta evidencia para «Consolidado»");

    for day in ["2026-01-01", "2026-01-08", "2026-01-25"] {
        record_evidence(
            &mut conn,
            &EvidenceInput {
                item_id: d.id,
                kind: "retrieval".into(),
                outcome: Some(RetrievalOutcome::Success),
                notes: String::new(),
                occurred_at: format!("{day}T09:00:00Z"),
                corrects_id: None,
            },
        )
        .unwrap();
    }
    assert!(change_status(&mut conn, d.id, KnowledgeStatus::Consolidated, "").is_err()); // no application yet
    record_application(
        &mut conn,
        &ApplicationInput {
            item_id: d.id,
            kind: "speaking".into(),
            description: "Reunión".into(),
            occurred_on: "2026-01-20".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    let ok = change_status(&mut conn, d.id, KnowledgeStatus::Consolidated, "").unwrap();
    assert_eq!(ok.status, KnowledgeStatus::Consolidated);
    assert_eq!(ok.last_reviewed_at.as_deref(), Some("2026-01-25T09:00:00Z"));

    let after = record_evidence(
        &mut conn,
        &EvidenceInput {
            item_id: d.id,
            kind: "retrieval".into(),
            outcome: Some(RetrievalOutcome::Fail),
            notes: String::new(),
            occurred_at: "2026-02-10T09:00:00Z".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    assert_eq!(after.status, KnowledgeStatus::Consolidating);
    let hist = list_status_history(&conn, d.id).unwrap();
    assert_eq!(hist[0].to_status, "consolidating");
    assert_eq!(hist[1].to_status, "consolidated");
}

#[test]
fn corrections_supersede_but_keep_records() {
    let mut conn = fresh();
    let d = {
        let i = input(&conn, "Callback", "humor", "callback");
        create_item(&mut conn, &i)
    }
    .unwrap();
    let d = record_application(
        &mut conn,
        &ApplicationInput {
            item_id: d.id,
            kind: "speaking".into(),
            description: "Cena".into(),
            occurred_on: "2026-12-01".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    let first = d.applications[0].id;
    let d = record_application(
        &mut conn,
        &ApplicationInput {
            item_id: d.id,
            kind: "speaking".into(),
            description: "Cena".into(),
            occurred_on: "2026-12-02".into(),
            corrects_id: Some(first),
        },
    )
    .unwrap();
    assert_eq!(d.applications.len(), 2);
    assert!(d.applications.iter().any(|a| a.id == first && a.corrected));
    assert!(d
        .status_options
        .iter()
        .any(|o| o.status == KnowledgeStatus::Applied && o.allowed));
}

#[test]
fn custom_card_type_with_retired_field() {
    let mut conn = fresh();
    crate::db::profile::create_custom_domain(&mut conn, "Jardinería").unwrap();
    let t = create_card_type(
        &mut conn,
        CardTypeInput {
            domain_id: Some("jardineria".into()),
            label: "Argumento filosófico".into(),
            fields: vec![
                FieldDef {
                    key: String::new(),
                    label: "Premisas".into(),
                    kind: FieldKind::List,
                    options: vec![],
                    archived: false,
                },
                FieldDef {
                    key: String::new(),
                    label: "Objeciones".into(),
                    kind: FieldKind::LongText,
                    options: vec![],
                    archived: false,
                },
            ],
        },
    )
    .unwrap();
    assert_eq!(t.fields[1].key, "objeciones");
    let mut i = ItemInput {
        title: "Cogito".into(),
        domain_id: "jardineria".into(),
        card_type_id: t.id,
        ..Default::default()
    };
    i.type_fields
        .insert("objeciones".into(), json!("Círculo cartesiano"));
    let d = create_item(&mut conn, &i).unwrap();

    let mut fields = t.fields.clone();
    fields[1].archived = true;
    let t2 = update_card_type(
        &mut conn,
        t.id,
        CardTypeInput {
            domain_id: t.domain_id.clone(),
            label: t.label.clone(),
            fields,
        },
    )
    .unwrap();
    assert!(t2.fields[1].archived);
    // Old values survive and the card can still be saved.
    let again = get_item(&conn, d.id).unwrap();
    assert_eq!(
        again.content.type_fields["objeciones"],
        "Círculo cartesiano"
    );
    update_item(&mut conn, d.id, 1, &again.content).unwrap();

    let dup = create_card_type(
        &mut conn,
        CardTypeInput {
            domain_id: Some("jardineria".into()),
            label: "argumento filosofico".into(),
            fields: vec![],
        },
    );
    assert!(dup.is_err());
    // Generic types work in custom domains.
    let generic = type_id(&conn, None, "note");
    create_item(
        &mut conn,
        &ItemInput {
            title: "Idea".into(),
            domain_id: "jardineria".into(),
            card_type_id: generic,
            ..Default::default()
        },
    )
    .unwrap();
}

#[test]
fn cards_persist_across_reopen_and_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    let id = {
        let mut conn = db::open(&path).unwrap();
        let i = input(&conn, "Imperio otomano", "history", "empire");
        create_item(&mut conn, &i).unwrap().id
    };
    let mut conn = db::open(&path).unwrap();
    let list = list_items(&conn, &ListFilter::default()).unwrap();
    assert_eq!(list[0].id, id);
    set_archived(&mut conn, id, true).unwrap();
    assert!(list_items(&conn, &ListFilter::default())
        .unwrap()
        .is_empty());
    assert_eq!(
        list_items(
            &conn,
            &ListFilter {
                include_archived: true,
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        1
    );
}
