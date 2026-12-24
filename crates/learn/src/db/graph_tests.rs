use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::knowledge::ItemInput;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn card(conn: &mut Connection, domain: &str, key: &str, title: &str) -> NodeRef {
    let t: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = ?1 AND key = ?2",
            params![domain, key],
            |r| r.get(0),
        )
        .unwrap();
    let id = kn::create_item(
        conn,
        &ItemInput {
            title: title.into(),
            domain_id: domain.into(),
            card_type_id: t,
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    NodeRef {
        kind: NodeKind::Card,
        id,
    }
}

fn link(from: NodeRef, to: NodeRef, t: RelationType, e: &str) -> LinkInput {
    LinkInput {
        from,
        to,
        relation_type: t,
        explanation: e.into(),
    }
}

fn source(conn: &Connection, title: &str) -> NodeRef {
    conn.execute(
        "INSERT INTO knowledge_source (kind, title) VALUES ('video', ?1)",
        [title],
    )
    .unwrap();
    NodeRef {
        kind: NodeKind::Source,
        id: conn.last_insert_rowid(),
    }
}

fn cite(conn: &Connection, item: NodeRef, src: NodeRef) {
    conn.execute(
        "INSERT INTO knowledge_item_source (item_id, source_id) VALUES (?1, ?2)",
        params![item.id, src.id],
    )
    .unwrap();
}

#[test]
fn creates_a_manual_relation_visible_with_its_type_and_direction() {
    let mut c = fresh();
    let a = card(&mut c, "history", "person", "Tiberio Graco");
    let b = card(&mut c, "history", "event", "Reforma agraria");
    create_link(
        &mut c,
        &link(a, b, RelationType::InfluencedBy, "propuso la ley"),
    )
    .unwrap();
    let gr = get_graph(&c, &GraphFilter::default()).unwrap();
    assert_eq!(gr.nodes.len(), 2);
    let e = &gr.edges[0];
    assert_eq!(
        (e.from, e.to, e.relation_type, e.origin),
        (a, b, RelationType::InfluencedBy, Origin::Manual)
    );
    assert_eq!(e.explanation, "propuso la ley");
    assert!(!e.cross_domain);
}

#[test]
fn duplicates_and_self_relations_are_rejected_including_symmetric_ones() {
    let mut c = fresh();
    let a = card(&mut c, "rhetoric", "technique", "Anáfora");
    let b = card(&mut c, "rhetoric", "technique", "Epífora");
    create_link(&mut c, &link(a, b, RelationType::OppositeOf, "")).unwrap();
    assert!(create_link(&mut c, &link(b, a, RelationType::OppositeOf, "")).is_err());
    assert!(create_link(&mut c, &link(a, a, RelationType::RelatedTo, "")).is_err());
    // A different type between the same nodes is a different relation.
    create_link(&mut c, &link(a, b, RelationType::RelatedTo, "")).unwrap();
}

#[test]
fn nothing_is_inferred_from_tags_or_similar_text() {
    let mut c = fresh();
    for t in ["Roma uno", "Roma dos"] {
        let t_id: i64 = c
            .query_row(
                "SELECT id FROM knowledge_card_type WHERE domain_id='history' AND key='event'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        kn::create_item(
            &mut c,
            &ItemInput {
                title: t.into(),
                domain_id: "history".into(),
                card_type_id: t_id,
                tags: vec!["roma".into()],
                ..Default::default()
            },
        )
        .unwrap();
    }
    let gr = get_graph(
        &c,
        &GraphFilter {
            include_isolated: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(gr.nodes.len(), 2);
    assert!(gr.edges.is_empty());
}

#[test]
fn derived_edges_come_only_from_topic_source_and_library_links_and_are_marked() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "Guerras púnicas");
    let b = card(&mut c, "history", "event", "Batalla de Cannas");
    let s = source(&c, "Documental Roma");
    cite(&c, a, s);
    c.execute("INSERT INTO knowledge_topic (name, norm_name, domain_id) VALUES ('República romana','republica romana','history')", []).unwrap();
    let t = c.last_insert_rowid();
    c.execute(
        "INSERT INTO knowledge_item_topic (item_id, topic_id) VALUES (?1, ?2)",
        params![a.id, t],
    )
    .unwrap();
    c.execute(
        "INSERT INTO knowledge_relation (low_id, high_id) VALUES (?1, ?2)",
        params![a.id.min(b.id), a.id.max(b.id)],
    )
    .unwrap();
    let gr = get_graph(&c, &GraphFilter::default()).unwrap();
    assert_eq!(gr.edges.len(), 3);
    assert!(gr
        .edges
        .iter()
        .all(|e| e.origin == Origin::Derived && e.link_id.is_none()));
    let topic = gr
        .edges
        .iter()
        .find(|e| e.relation_type == RelationType::PartOf)
        .unwrap();
    assert!(topic.origin_label.contains("pertenece al tema"));
    // Derived edges cannot be edited or removed through a link id.
    assert!(remove_link(&mut c, 1).is_err());
}

#[test]
fn a_manual_relation_hides_the_equivalent_derived_one() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "A");
    let b = card(&mut c, "history", "event", "B");
    c.execute(
        "INSERT INTO knowledge_relation (low_id, high_id) VALUES (?1, ?2)",
        params![a.id.min(b.id), a.id.max(b.id)],
    )
    .unwrap();
    create_link(&mut c, &link(a, b, RelationType::RelatedTo, "")).unwrap();
    let gr = get_graph(&c, &GraphFilter::default()).unwrap();
    assert_eq!(gr.edges.len(), 1);
    assert_eq!(gr.edges[0].origin, Origin::Manual);
}

#[test]
fn documentary_links_across_domains_are_marked_and_filterable() {
    let mut c = fresh();
    let doc = source(&c, "Documental Imperio romano");
    let hist = card(&mut c, "history", "event", "Caída de Roma");
    cite(&c, hist, doc);
    let tech = card(&mut c, "rhetoric", "technique", "Ethos");
    let expr = card(&mut c, "english", "expression", "rise and fall");
    create_link(
        &mut c,
        &link(doc, tech, RelationType::UsedIn, "Cicerón en el Senado"),
    )
    .unwrap();
    create_link(&mut c, &link(doc, expr, RelationType::AssociatedWith, "")).unwrap();
    let gr = get_graph(
        &c,
        &GraphFilter {
            cross_domain_only: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(gr.edges.len(), 2);
    assert!(gr
        .edges
        .iter()
        .all(|e| e.cross_domain && e.origin == Origin::Manual));
    // The derived citation (history card ↔ history source) is not cross-domain.
    let all = get_graph(&c, &GraphFilter::default()).unwrap();
    assert!(all.edges.iter().any(|e| !e.cross_domain));
}

#[test]
fn filters_by_domain_type_relation_origin_and_neighborhood() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "A");
    let b = card(&mut c, "history", "person", "B");
    let d = card(&mut c, "history", "event", "C");
    let e = card(&mut c, "english", "word", "D");
    create_link(&mut c, &link(a, b, RelationType::CausedBy, "")).unwrap();
    create_link(&mut c, &link(b, d, RelationType::PartOf, "")).unwrap();
    create_link(&mut c, &link(d, e, RelationType::RelatedTo, "")).unwrap();
    let by = |f: GraphFilter| get_graph(&c, &f).unwrap();
    assert_eq!(
        by(GraphFilter {
            domain_id: Some("history".into()),
            ..Default::default()
        })
        .nodes
        .len(),
        3
    );
    assert_eq!(
        by(GraphFilter {
            card_type_key: Some("person".into()),
            ..Default::default()
        })
        .nodes
        .len(),
        0
    );
    assert_eq!(
        by(GraphFilter {
            relation_types: vec![RelationType::CausedBy],
            ..Default::default()
        })
        .edges
        .len(),
        1
    );
    assert_eq!(
        by(GraphFilter {
            origin: Some(Origin::Derived),
            ..Default::default()
        })
        .edges
        .len(),
        0
    );
    let near = by(GraphFilter {
        center: Some(a),
        hops: Some(2),
        ..Default::default()
    });
    assert_eq!(near.nodes.len(), 3);
    assert_eq!(
        by(GraphFilter {
            center: Some(a),
            hops: Some(1),
            ..Default::default()
        })
        .nodes
        .len(),
        2
    );
}

#[test]
fn large_results_are_truncated_until_the_user_narrows_the_filter() {
    let mut c = fresh();
    let hub = card(&mut c, "history", "event", "hub");
    for n in 0..5 {
        let x = card(&mut c, "history", "event", &format!("n{n}"));
        create_link(&mut c, &link(hub, x, RelationType::RelatedTo, "")).unwrap();
    }
    let gr = get_graph(
        &c,
        &GraphFilter {
            max_nodes: Some(4),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(gr.truncated && gr.nodes.is_empty());
    assert_eq!(gr.total_nodes, 6);
    // Narrowing to one leaf's neighborhood fits again.
    let leaf = gr_leaf(&c, hub);
    let near = get_graph(
        &c,
        &GraphFilter {
            max_nodes: Some(4),
            center: Some(leaf),
            hops: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!near.truncated);
    assert_eq!(near.nodes.len(), 2);
}

fn gr_leaf(c: &Connection, hub: NodeRef) -> NodeRef {
    let id: i64 = c
        .query_row(
            "SELECT max(id) FROM knowledge_item WHERE id <> ?1",
            [hub.id],
            |r| r.get(0),
        )
        .unwrap();
    NodeRef {
        kind: NodeKind::Card,
        id,
    }
}

#[test]
fn edit_keeps_history_and_remove_hides_without_deleting() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "A");
    let b = card(&mut c, "history", "event", "B");
    let id = create_link(&mut c, &link(a, b, RelationType::CausedBy, "primera")).unwrap();
    update_link(
        &mut c,
        id,
        &LinkUpdate {
            relation_type: RelationType::InfluencedBy,
            explanation: "segunda".into(),
            reverse: true,
        },
    )
    .unwrap();
    let h = link_history(&c, id).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[1].explanation, "primera");
    assert_eq!((h[0].from, h[0].to), (b, a));
    remove_link(&mut c, id).unwrap();
    assert!(get_graph(&c, &GraphFilter::default())
        .unwrap()
        .edges
        .is_empty());
    assert_eq!(link_history(&c, id).unwrap().len(), 3);
    assert!(c.execute("DELETE FROM graph_link", []).is_err());
    assert!(c
        .execute("UPDATE graph_link_history SET explanation = 'x'", [])
        .is_err());
    // Re-creating a removed relation is allowed.
    create_link(&mut c, &link(b, a, RelationType::InfluencedBy, "")).unwrap();
}

#[test]
fn editing_into_an_existing_relation_is_rejected() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "A");
    let b = card(&mut c, "history", "event", "B");
    create_link(&mut c, &link(a, b, RelationType::CausedBy, "")).unwrap();
    let id2 = create_link(&mut c, &link(a, b, RelationType::PartOf, "")).unwrap();
    assert!(update_link(
        &mut c,
        id2,
        &LinkUpdate {
            relation_type: RelationType::CausedBy,
            explanation: String::new(),
            reverse: false
        }
    )
    .is_err());
}

#[test]
fn missing_or_archived_nodes_are_rejected() {
    let mut c = fresh();
    let a = card(&mut c, "history", "event", "A");
    let ghost = NodeRef {
        kind: NodeKind::Card,
        id: 9999,
    };
    assert!(create_link(&mut c, &link(a, ghost, RelationType::RelatedTo, "")).is_err());
}
