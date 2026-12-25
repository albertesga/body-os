use super::*;
use crate::db::knowledge::{
    create_item, get_item, get_version, list_versions, record_application, record_evidence,
};
use crate::db::knowledge_organization::{create_collection, create_topic, NodeInput};
use crate::db::{self};

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn type_id(conn: &Connection, domain: Option<&str>, key: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM knowledge_card_type WHERE domain_id IS ?1 AND key = ?2",
        params![domain, key],
        |r| r.get(0),
    )
    .unwrap()
}

const CSV10: &str = "title,domain,type\n\
a,english,idiom\nb,english,idiom\n,english,idiom\nd,english,idiom\ne,english,idiom\n\
f,english,idiom\n,english,idiom\nh,english,idiom\ni,english,idiom\nj,english,idiom\n";

#[test]
fn csv_with_errors_previews_valid_rows_and_commits_them() {
    let mut conn = fresh();
    let p = prepare(&conn, ImportFormat::Csv, "x.csv", CSV10.into()).unwrap();
    let preview = p.preview("p1");
    assert_eq!(preview.cards.len(), 8);
    assert_eq!(
        preview
            .errors
            .iter()
            .map(|e| e.position.as_str())
            .collect::<Vec<_>>(),
        vec!["fila 4", "fila 8"]
    );
    // Nothing is written by the preview.
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 0);
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_import"), 0);
    let s = commit(&mut conn, &p, &[]).unwrap();
    assert_eq!((s.created, s.errors), (8, 2));
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_item"), 8);
    assert_eq!(
        count(&conn, "SELECT count(*) FROM knowledge_import_record"),
        10
    );
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM knowledge_import_record WHERE outcome = 'error'"
        ),
        2
    );
    let raw: String = conn
        .query_row("SELECT raw_content FROM knowledge_import", [], |r| r.get(0))
        .unwrap();
    assert_eq!(raw, CSV10);
}

#[test]
fn csv_type_fields_and_unknown_domain_or_type() {
    let mut conn = fresh();
    let csv = "title,domain,type,field:spanish_meaning\nbreak the ice,english,idiom,romper el hielo\nx,jardineria,note,\ny,english,nope,\n";
    let p = prepare(&conn, ImportFormat::Csv, "x.csv", csv.into()).unwrap();
    assert_eq!(p.cards.len(), 1);
    assert_eq!(p.errors.len(), 2);
    assert!(p.errors[0].0.message.contains("dominio"));
    assert!(p.errors[1].0.message.contains("tipo"));
    let s = commit(&mut conn, &p, &[]).unwrap();
    let d = get_item(&conn, s.item_ids[0]).unwrap();
    assert_eq!(d.card_type.key, "idiom");
    assert_eq!(d.content.type_fields["spanish_meaning"], "romper el hielo");
}

#[test]
fn markdown_status_is_recomputed_and_unknown_sections_kept() {
    let mut conn = fresh();
    let md = "# Maratón\ndominio: Historia\ntipo: Acontecimiento\nestado: consolidado\nfuente: Heródoto\ntipo_fuente: libro\n\n\
              ## Mi explicación\nLos atenienses vencen.\n\n## Fecha\n490 a.C.\n\n## Curiosidades\nFilípides.\n";
    let p = prepare(&conn, ImportFormat::Markdown, "notas.md", md.into()).unwrap();
    let card = &p.preview("p").cards[0];
    assert_eq!(card.status, KnowledgeStatus::Understanding);
    assert!(card
        .warnings
        .iter()
        .any(|w| w.contains("no está respaldado")));
    let s = commit(&mut conn, &p, &[]).unwrap();
    let d = get_item(&conn, s.item_ids[0]).unwrap();
    assert_eq!(d.status, KnowledgeStatus::Understanding);
    assert_eq!(d.content.type_fields["date"]["start"]["year"], -490);
    assert!(d.content.notes.contains("Curiosidades:\nFilípides."));
    assert_eq!(d.citations[0].source.title, "Heródoto");
    // Version 1 is an import linked to its raw record.
    let v = list_versions(&conn, d.id).unwrap();
    assert_eq!((v.len(), v[0].change_kind.as_str()), (1, "import"));
    let snap = get_version(&conn, d.id, 1).unwrap();
    assert_eq!(snap.payload.status, KnowledgeStatus::Understanding);
    let rec = get_import_record(&conn, snap.payload.import_record_id.unwrap()).unwrap();
    assert_eq!(
        (rec.file_name.as_str(), rec.outcome.as_str(), rec.item_id),
        ("notas.md", "created", Some(d.id))
    );
    assert!(rec.raw_text.starts_with("# Maratón"));
}

#[test]
fn duplicates_exact_possible_and_in_file() {
    let mut conn = fresh();
    let idiom = type_id(&conn, Some("english"), "idiom");
    let existing = create_item(
        &mut conn,
        &ItemInput {
            title: "break the ice".into(),
            domain_id: "english".into(),
            card_type_id: idiom,
            ..Default::default()
        },
    )
    .unwrap();
    let csv = "title,domain,type\nBreak the  Ice,english,idiom\nbreak the ice,english,phrasal_verb\nnew one,english,idiom\nNew One!,english,idiom\n";
    let p = prepare(&conn, ImportFormat::Csv, "d.csv", csv.into()).unwrap();
    let cards = p.preview("p").cards;
    let kinds: Vec<_> = cards
        .iter()
        .map(|c| c.duplicate.as_ref().map(|d| d.kind))
        .collect();
    assert_eq!(
        kinds,
        vec![
            Some(DuplicateKind::Exact),
            Some(DuplicateKind::Possible),
            None,
            Some(DuplicateKind::InFile)
        ]
    );
    assert_eq!(
        cards[0].duplicate.as_ref().unwrap().item_id,
        Some(existing.id)
    );
    let defaults: Vec<_> = cards.iter().map(|c| c.default_decision).collect();
    assert_eq!(
        defaults,
        vec![
            Decision::Skip,
            Decision::Create,
            Decision::Create,
            Decision::Skip
        ]
    );
    // The user can override: create the in-file duplicate too.
    let s = commit(
        &mut conn,
        &p,
        &[CardDecision {
            index: 3,
            decision: Decision::Create,
        }],
    )
    .unwrap();
    assert_eq!((s.created, s.skipped_duplicate, s.skipped_user), (3, 1, 0));

    let m = check_duplicates(&conn, "BREAK THE ICE", "english", idiom, None).unwrap();
    assert_eq!(m.len(), 2);
    assert!(m[0].exact && m[0].item_id == existing.id && !m[1].exact);
    assert!(
        check_duplicates(&conn, "break the ice", "english", idiom, Some(existing.id))
            .unwrap()
            .iter()
            .all(|d| !d.exact)
    );
}

#[test]
fn import_history_is_immutable() {
    let mut conn = fresh();
    let p = prepare(
        &conn,
        ImportFormat::Csv,
        "x.csv",
        "title,domain\na,english\n".into(),
    )
    .unwrap();
    commit(&mut conn, &p, &[]).unwrap();
    assert!(conn.execute("DELETE FROM knowledge_import", []).is_err());
    assert!(conn
        .execute("UPDATE knowledge_import SET file_name = 'y'", [])
        .is_err());
    assert!(conn
        .execute("DELETE FROM knowledge_import_record", [])
        .is_err());
    assert!(conn
        .execute("UPDATE knowledge_import_record SET raw_text = 'z'", [])
        .is_err());
    assert!(conn
        .execute("UPDATE knowledge_import_record SET item_id = NULL", [])
        .is_err());
}

#[test]
fn json_round_trip_into_an_empty_library() {
    let mut a = fresh();
    let ct = crate::db::knowledge::create_card_type(
        &mut a,
        CardTypeInput {
            domain_id: Some("rhetoric".into()),
            label: "Figura propia".into(),
            fields: vec![FieldDef {
                key: String::new(),
                label: "Efecto".into(),
                kind: FieldKind::Text,
                options: vec![],
                archived: false,
            }],
        },
    )
    .unwrap();
    let topic = create_topic(
        &mut a,
        &NodeInput {
            name: "Grecia".into(),
            domain_id: Some("history".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let sub = create_topic(
        &mut a,
        &NodeInput {
            name: "Guerras médicas".into(),
            parent_id: Some(topic.id),
            ..Default::default()
        },
    )
    .unwrap();
    let col = create_collection(
        &mut a,
        &NodeInput {
            name: "Favoritas".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let event = type_id(&a, Some("history"), "event");
    let first = create_item(
        &mut a,
        &ItemInput {
            title: "Maratón".into(),
            domain_id: "history".into(),
            card_type_id: event,
            own_explanation: "Victoria ateniense".into(),
            topic_ids: vec![sub.id],
            collection_ids: vec![col.id],
            tags: vec!["batallas".into()],
            examples: vec![ExampleInput {
                id: None,
                kind: ExampleKind::Example,
                text: "ejemplo".into(),
                translation: String::new(),
            }],
            citations: vec![CitationInput {
                id: None,
                source_id: None,
                new_source: Some(SourceInput {
                    kind: SourceKind::Book,
                    title: "Historias".into(),
                    author: "Heródoto".into(),
                    url: String::new(),
                    publisher: String::new(),
                    published_on: String::new(),
                    reliability_notes: String::new(),
                }),
                page: "VI".into(),
                timestamp_seconds: None,
                excerpt: String::new(),
                captured_at: None,
                notes: String::new(),
                excerpt_id: None,
                timestamp_id: None,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    create_item(
        &mut a,
        &ItemInput {
            title: "Anáfora".into(),
            domain_id: "rhetoric".into(),
            card_type_id: ct.id,
            related_item_ids: vec![first.id],
            type_fields: serde_json::json!({ ct.fields[0].key.clone(): "ritmo" })
                .as_object()
                .unwrap()
                .clone(),
            ..Default::default()
        },
    )
    .unwrap();
    for day in ["2026-11-01", "2026-11-10", "2026-11-30"] {
        record_evidence(
            &mut a,
            &EvidenceInput {
                item_id: first.id,
                kind: "retrieval".into(),
                outcome: Some(crate::domain::knowledge_status::RetrievalOutcome::Success),
                notes: String::new(),
                occurred_at: format!("{day}T09:00:00Z"),
                corrects_id: None,
            },
        )
        .unwrap();
    }
    record_application(
        &mut a,
        &ApplicationInput {
            item_id: first.id,
            kind: "writing".into(),
            description: "Ensayo".into(),
            occurred_on: "2026-12-01".into(),
            corrects_id: None,
        },
    )
    .unwrap();
    crate::db::knowledge::change_status(&mut a, first.id, KnowledgeStatus::Consolidated, "")
        .unwrap();

    let file = export_file(&a, None).unwrap();
    assert_eq!(file.items.len(), 2);
    assert_eq!(file.card_types.len(), 1);
    assert!(!file.items[0].versions.is_empty() && !file.items[0].status_history.is_empty());
    let text = serde_json::to_string_pretty(&file).unwrap();

    let mut b = fresh();
    let p = prepare(&b, ImportFormat::Json, "export.json", text).unwrap();
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let s = commit(&mut b, &p, &[]).unwrap();
    assert_eq!(s.created, 2);
    let m = get_item(&b, s.item_ids[0]).unwrap();
    let orig = get_item(&a, first.id).unwrap();
    assert_eq!(m.uid, orig.uid);
    assert_eq!(m.status, KnowledgeStatus::Consolidated);
    assert_eq!(m.content.title, orig.content.title);
    assert_eq!(m.content.tags, orig.content.tags);
    assert_eq!(m.content.examples.len(), 1);
    assert_eq!(m.citations[0].source.author, "Heródoto");
    assert_eq!(m.citations[0].page, "VI");
    let dates = |d: &crate::db::knowledge::ItemDetail| {
        d.evidence
            .iter()
            .map(|e| e.occurred_at.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(dates(&m), dates(&orig));
    assert!(m.evidence.iter().all(|e| e.origin == "import"));
    assert_eq!(m.applications[0].occurred_on, "2026-12-01");
    assert_eq!(
        tree_path(&b, "knowledge_topic", m.content.topic_ids[0]).unwrap(),
        vec!["Grecia", "Guerras médicas"]
    );
    assert_eq!(
        tree_path(&b, "knowledge_collection", m.content.collection_ids[0]).unwrap(),
        vec!["Favoritas"]
    );
    let r = get_item(&b, s.item_ids[1]).unwrap();
    assert_eq!(r.card_type.label, "Figura propia");
    assert_eq!(
        r.related.iter().map(|x| x.id).collect::<Vec<_>>(),
        vec![m.id]
    );

    // Re-importing the same file into the same library proposes skipping everything.
    let again = prepare(
        &b,
        ImportFormat::Json,
        "export.json",
        serde_json::to_string(&file).unwrap(),
    )
    .unwrap();
    assert!(again
        .preview("p")
        .cards
        .iter()
        .all(|c| c.default_decision == Decision::Skip));
}

#[test]
fn json_status_is_capped_by_evidence() {
    let mut conn = fresh();
    let json = serde_json::json!({
        "format": "learn-os.knowledge", "version": 1,
        "items": [{ "uid": "abc", "domainId": "english", "cardTypeKey": "idiom", "cardTypeDomainId": "english",
                    "status": "consolidated", "content": { "title": "spill the beans" } }]
    });
    let p = prepare(&conn, ImportFormat::Json, "f.json", json.to_string()).unwrap();
    assert_eq!(p.preview("p").cards[0].status, KnowledgeStatus::Captured);
    let s = commit(&mut conn, &p, &[]).unwrap();
    assert_eq!(
        get_item(&conn, s.item_ids[0]).unwrap().status,
        KnowledgeStatus::Captured
    );
}

#[test]
fn decisions_out_of_range_are_rejected() {
    let mut conn = fresh();
    let p = prepare(
        &conn,
        ImportFormat::Csv,
        "x.csv",
        "title,domain\na,english\n".into(),
    )
    .unwrap();
    assert!(commit(
        &mut conn,
        &p,
        &[CardDecision {
            index: 5,
            decision: Decision::Create
        }]
    )
    .is_err());
    assert_eq!(count(&conn, "SELECT count(*) FROM knowledge_import"), 0);
}
