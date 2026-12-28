use super::*;
use crate::db::{self, knowledge as kn};
use crate::domain::knowledge::ItemInput;
use crate::domain::starter_pack::{quality_problems, validate};

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn module_sel(domain: &str, keys: &[&str]) -> StarterSelection {
    StarterSelection {
        domain_id: Some(domain.into()),
        module_keys: keys.iter().map(|k| k.to_string()).collect(),
    }
}

fn import(conn: &mut Connection, sel: &StarterSelection) -> ImportSummary {
    let p = prepare(conn, sel).unwrap();
    commit(conn, &p, &[]).unwrap()
}

fn study(conn: &mut Connection, ids: &[i64]) {
    for id in ids {
        kn::record_evidence(
            conn,
            &kn::EvidenceInput {
                item_id: *id,
                kind: "practice".into(),
                outcome: None,
                notes: String::new(),
                occurred_at: "2026-12-01T10:00:00Z".into(),
                corrects_id: None,
            },
        )
        .unwrap();
    }
}

fn total_cards() -> usize {
    packs()
        .iter()
        .flat_map(|p| &p.modules)
        .map(|m| m.cards.len())
        .sum()
}

fn domain<'a>(path: &'a StarterPath, id: &str) -> &'a DomainPath {
    path.domains.iter().find(|d| d.domain_id == id).unwrap()
}

#[test]
fn bundled_packs_are_valid_and_meet_the_content_rules() {
    let conn = fresh();
    assert_eq!(packs().len(), BUNDLED.len(), "every bundled file parses");
    for (id, text) in BUNDLED {
        let pack = sp::parse_pack(text).unwrap();
        assert_eq!(pack.domain_id, *id);
        let types: BTreeSet<String> = conn
            .prepare("SELECT key FROM knowledge_card_type WHERE domain_id = ?1")
            .unwrap()
            .query_map([id], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let options: BTreeSet<String> = conn
            .prepare("SELECT key FROM domain_option WHERE domain_id = ?1")
            .unwrap()
            .query_map([id], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            validate(&pack, &types, &options),
            Vec::<String>::new(),
            "{id}"
        );
        assert_eq!(quality_problems(&pack, text), Vec::<String>::new(), "{id}");
    }
}

#[test]
fn core_pack_covers_the_module_map() {
    let shape: Vec<(String, usize, usize)> = packs()
        .iter()
        .map(|p| {
            let cards = p.modules.iter().map(|m| m.cards.len()).sum();
            (p.domain_id.clone(), p.modules.len(), cards)
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("english".to_string(), 82, 820),
            ("history".into(), 78, 402),
            ("rhetoric".into(), 24, 192),
            ("humor".into(), 21, 159),
            ("core-economics".into(), 12, 96),
            ("core-science".into(), 12, 96),
            ("core-philosophy".into(), 12, 96),
            ("core-music-production".into(), 60, 180)
        ]
    );
    let history = packs().iter().find(|p| p.domain_id == "history").unwrap();
    let eras: BTreeSet<&str> = history
        .modules
        .iter()
        .filter_map(|m| m.era.as_deref())
        .collect();
    assert_eq!(eras.len(), 13);
    // A block is one consecutive run of modules: the path shows each name once.
    for p in packs() {
        let mut blocks: Vec<&str> = p
            .modules
            .iter()
            .map(|m| m.era.as_deref().unwrap())
            .collect();
        blocks.dedup();
        let unique: BTreeSet<&str> = blocks.iter().copied().collect();
        assert_eq!(blocks.len(), unique.len(), "{}", p.domain_id);
    }
    // English goes up by blocks. Pronunciation is transversal (no level).
    let english = packs().iter().find(|p| p.domain_id == "english").unwrap();
    let mut floors: Vec<(&str, u8)> = vec![];
    for m in &english.modules {
        let Some(level) = m.level.as_deref() else {
            continue;
        };
        let floor = sp::level_band(level).unwrap().0;
        let block = m.era.as_deref().unwrap();
        match floors.last_mut() {
            Some((b, f)) if *b == block => *f = (*f).min(floor),
            _ => floors.push((block, floor)),
        }
    }
    assert!(
        floors.windows(2).all(|w| w[0].1 <= w[1].1),
        "English goes from lower to higher level: {floors:?}"
    );
}

#[test]
fn published_modules_and_cards_keep_their_identity() {
    for (published, cards) in [
        (
            include_str!("../../starter-pack/published/2026.12.2.txt"),
            1115,
        ),
        (
            include_str!("../../starter-pack/published/2026.12.3.txt"),
            1213,
        ),
    ] {
        assert_eq!(kept_identities(published), cards);
    }
}

/// Cards of a published version, after checking that they are still where they were.
fn kept_identities(published: &str) -> usize {
    let mut checked = 0;
    for line in published.lines() {
        let mut parts = line.split(' ');
        let (domain, key) = (parts.next().unwrap(), parts.next().unwrap());
        let pack = packs().iter().find(|p| p.domain_id == domain).unwrap();
        let module = pack.modules.iter().find(|m| m.key == key);
        let uids: Vec<&str> = module
            .unwrap_or_else(|| panic!("module {key} is gone"))
            .cards
            .iter()
            .map(|c| c.uid.as_str())
            .collect();
        let before: Vec<&str> = parts.collect();
        checked += before.len();
        assert_eq!(uids, before, "{key}");
    }
    checked
}

#[test]
fn first_use_recommends_module_one_everywhere() {
    let conn = fresh();
    let path = get_path(&conn).unwrap();
    assert!(path.library_empty);
    assert_eq!(path.domains.len(), 8);
    for d in &path.domains {
        let next = d.next.as_ref().unwrap();
        assert_eq!(next.key, d.modules[0].key, "{}", d.domain_id);
        assert!(d.modules.iter().all(|m| !m.imported));
    }
}

#[test]
fn importing_a_module_creates_cards_topics_and_path_order_without_evidence() {
    let mut conn = fresh();
    let key = "hi-03-07"; // Roma · Monarquía y República
    let s = import(&mut conn, &module_sel("history", &[key]));
    assert_eq!(s.created, 4);
    let ev: i64 = conn
        .query_row("SELECT count(*) FROM knowledge_evidence", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ev, 0);
    let statuses: Vec<String> = conn
        .prepare("SELECT DISTINCT status FROM knowledge_item")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(statuses, ["captured"]);
    let orders: Vec<i64> = conn
        .prepare("SELECT card_order FROM starter_pack_item ORDER BY card_order")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(orders, [1, 2, 3, 4]);
    let path = get_path(&conn).unwrap();
    let h = domain(&path, "history");
    let m = h.modules.iter().find(|m| m.key == key).unwrap();
    assert!(m.imported && m.topic_id.is_some());
    assert_eq!(m.pending_new, 4);
    assert_eq!(m.status_counts.get("captured"), Some(&4));
    // An added module is recommended before the ones that are not in the library, and it is not
    // "in progress" until one of its cards is studied.
    let next = h.next.as_ref().unwrap();
    assert_eq!((next.key.as_str(), next.rule.as_str()), (key, "order"));
    let first: i64 = conn
        .query_row("SELECT min(item_id) FROM starter_pack_item", [], |r| {
            r.get(0)
        })
        .unwrap();
    study(&mut conn, &[first]);
    let path = get_path(&conn).unwrap();
    let next = domain(&path, "history").next.as_ref().unwrap();
    assert_eq!(
        (next.key.as_str(), next.rule.as_str()),
        (key, "in_progress")
    );
    // The import is kept like any other one.
    let imports = imp::list_imports(&conn).unwrap();
    assert!(imports[0].file_name.starts_with("starter-pack/core@"));
}

#[test]
fn an_existing_card_is_linked_not_duplicated() {
    let mut conn = fresh();
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'english' AND key = 'phrasal_verb'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mine = kn::create_item(
        &mut conn,
        &ItemInput {
            title: "Give up".into(),
            domain_id: "english".into(),
            card_type_id: type_id,
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let p = prepare(&conn, &module_sel("english", &["en-05-phrasal-1"])).unwrap();
    let preview = p.pending.preview("x");
    let dup = preview.cards.iter().find(|c| c.title == "give up").unwrap();
    assert!(dup.duplicate.is_some());
    let s = commit(&mut conn, &p, &[]).unwrap();
    assert_eq!((s.created, s.skipped_duplicate), (9, 1));
    let linked: (i64, bool) = conn
        .query_row(
            "SELECT item_id, linked_existing FROM starter_pack_item WHERE uid = 'starter-core-en-05-02'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(linked, (mine, true));
}

#[test]
fn reimporting_the_same_module_creates_nothing() {
    let mut conn = fresh();
    import(&mut conn, &module_sel("humor", &["hu-01-anatomy"]));
    let s = import(&mut conn, &module_sel("humor", &["hu-01-anatomy"]));
    assert_eq!((s.created, s.skipped_duplicate), (0, 7));
}

#[test]
fn whole_pack_import_and_starter_tables_are_append_only() {
    let mut conn = fresh();
    let s = import(&mut conn, &StarterSelection::default());
    assert_eq!(s.created, total_cards());
    assert!(conn.execute("DELETE FROM starter_pack_item", []).is_err());
    assert!(conn
        .execute("UPDATE starter_pack_import SET module_key = 'x'", [])
        .is_err());
    let path = get_path(&conn).unwrap();
    assert!(path
        .domains
        .iter()
        .all(|d| d.modules.iter().all(|m| m.imported)));
}

#[test]
fn unknown_module_or_missing_domain_is_a_validation_error() {
    let conn = fresh();
    assert!(prepare(&conn, &module_sel("history", &["nope"])).is_err());
    let sel = StarterSelection {
        domain_id: None,
        module_keys: vec!["hi-01-01".into()],
    };
    assert!(prepare(&conn, &sel).is_err());
    assert!(module_cards("english", "nope").is_err());
    assert_eq!(module_cards("english", "en-01-survival").unwrap().len(), 10);
}

#[test]
fn profile_affinity_picks_rome_after_the_base_module() {
    let mut conn = fresh();
    for (key, imp) in [("roman", 5), ("medieval", 2)] {
        conn.execute(
            "INSERT INTO user_domain_option (domain_id, option_id, importance)
             SELECT 'history', id, ?2 FROM domain_option WHERE domain_id = 'history' AND key = ?1",
            params![key, imp],
        )
        .unwrap();
    }
    // Module 1 (base) imported and studied.
    import(&mut conn, &module_sel("history", &["hi-01-01"]));
    let ids: Vec<i64> = conn
        .prepare("SELECT item_id FROM starter_pack_item")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    study(&mut conn, &ids);
    let path = get_path(&conn).unwrap();
    let next = domain(&path, "history").next.clone().unwrap();
    assert_eq!(next.rule, "affinity");
    assert!(next.title.starts_with("Roma"), "{next:?}");
    assert!(next.reason.contains("importancia 5"), "{next:?}");
}

#[test]
fn english_level_marks_lower_modules_as_optional() {
    let conn = fresh();
    conn.execute(
        "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES ('english', NULL, 'cefr', 'B1', NULL)",
        [],
    )
    .unwrap();
    let path = get_path(&conn).unwrap();
    let en = domain(&path, "english");
    let below: Vec<&str> = en
        .modules
        .iter()
        .filter(|m| m.below_level)
        .map(|m| m.level.as_deref().unwrap())
        .collect();
    assert!(
        below.iter().all(|l| l.starts_with('A') && !l.contains('B')),
        "{below:?}"
    );
    assert!(!below.is_empty());
    // Module 1 is base, but below the level: among the modules whose band contains B1,
    // the one closest to the most important option wins.
    let next = en.next.as_ref().unwrap();
    assert_eq!(next.key, "en-20-prepositions", "no affinity: path order");
    conn.execute(
        "INSERT INTO user_domain_option (domain_id, option_id, importance)
         SELECT 'english', id, 5 FROM domain_option WHERE domain_id = 'english' AND key = 'social_english'",
        [],
    )
    .unwrap();
    let path = get_path(&conn).unwrap();
    let next = domain(&path, "english").next.clone().unwrap();
    assert_eq!(
        (next.key.as_str(), next.rule.as_str()),
        ("en-07-social", "affinity")
    );
    assert!(
        next.reason.contains("tu nivel declarado es B1"),
        "{}",
        next.reason
    );
}

#[test]
fn from_b1_to_b2_the_programme_goes_before_the_old_topics() {
    let mut conn = fresh();
    // The library of the previous version, with a lower topic half done.
    let published = include_str!("../../starter-pack/published/2026.12.3.txt");
    let old: Vec<&str> = published
        .lines()
        .filter_map(|l| l.strip_prefix("english ")?.split(' ').next())
        .collect();
    assert_eq!(old.len(), 46);
    import(&mut conn, &module_sel("english", &old));
    let first: i64 = conn
        .query_row(
            "SELECT min(item_id) FROM starter_pack_item WHERE module_key = 'en-05-phrasal-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    study(&mut conn, &[first]);
    let next = |conn: &Connection| {
        let path = get_path(conn).unwrap();
        domain(&path, "english").next.clone().unwrap()
    };
    assert_eq!(next(&conn).key, "en-05-phrasal-1");
    conn.execute(
        "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES ('english', NULL, 'cefr', 'B1', 'B2')",
        [],
    )
    .unwrap();
    let n = next(&conn);
    assert_eq!(n.key, "en-47-buying-time");
    assert!(n.reason.contains("tu objetivo, B2"), "{}", n.reason);
    let path = get_path(&conn).unwrap();
    let en = domain(&path, "english");
    assert!(en.modules.iter().filter(|m| m.below_level).all(|m| !m
        .level
        .as_deref()
        .unwrap()
        .contains("B2")));
    assert!(en
        .modules
        .iter()
        .any(|m| m.below_level && m.level.as_deref() == Some("B1")));
    // New cards of the topics that lead to B2 go before the started one that does not.
    let ids = crate::db::focus::domain_item_ids(&conn, "english").unwrap();
    let at = |key: &str| {
        let id: i64 = conn
            .query_row(
                "SELECT max(item_id) FROM starter_pack_item WHERE module_key = ?1",
                [key],
                |r| r.get(0),
            )
            .unwrap();
        ids.iter().position(|x| *x == id).unwrap()
    };
    assert!(at("en-09-storytelling") < at("en-05-phrasal-1"));
}

#[test]
fn plan_info_reports_current_and_next_module() {
    let mut conn = fresh();
    let info = plan_info(&conn, "rhetoric").unwrap().unwrap();
    assert_eq!(info.current, None);
    assert_eq!(info.unimported.as_ref().map(|u| u.1), Some(1));
    import(&mut conn, &module_sel("rhetoric", &["rh-01-foundations"]));
    let info = plan_info(&conn, "rhetoric").unwrap().unwrap();
    let (title, order, pending) = info.current.unwrap();
    assert_eq!((title.as_str(), order, pending), ("Fundamentos", 1, 8));
    assert_eq!(info.unimported, None);
}

#[test]
fn daily_plan_block_for_the_path_can_be_accepted() {
    use crate::db::planning::{accept_blocks, get_plan, AcceptBlock};
    let mut conn = fresh();
    conn.execute_batch(
        "INSERT OR IGNORE INTO user_profile (id) VALUES (1);
         UPDATE user_profile SET onboarding_completed_at = '2026-12-01T00:00:00Z' WHERE id = 1;
         UPDATE learning_budget SET daily_minutes = 60, weekly_minutes = 300, review_share_pct = 40, max_new_concepts = 10;
         INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format) VALUES ('rhetoric', 1, 120, 'focus');
         INSERT OR REPLACE INTO weekly_availability (day_of_week, is_study_day, available_minutes)
           VALUES (0,1,60),(1,1,60),(2,1,60),(3,1,60),(4,1,60),(5,1,60),(6,1,60);",
    )
    .unwrap();
    import(&mut conn, &module_sel("rhetoric", &["rh-01-foundations"]));
    let plan = get_plan(&conn, None, false, Some(0)).unwrap();
    let today = plan.date.clone();
    let b = plan
        .blocks
        .iter()
        .find(|b| b.title.starts_with("Ruta de inicio"))
        .unwrap_or_else(|| panic!("path block in the plan: {:?}", plan));
    let ids = accept_blocks(
        &mut conn,
        &today,
        &[AcceptBlock {
            kind_key: b.entry_kind.clone(),
            domain_id: Some(b.domain_id.clone()),
            title: b.title.clone(),
            minutes: b.minutes,
            linked_kind: b.linked_kind.clone(),
            linked_id: b.linked_id,
            notes: String::new(),
        }],
    )
    .unwrap();
    assert_eq!(ids.len(), 1);
}

#[test]
fn focus_scope_puts_path_cards_first_in_path_order() {
    let mut conn = fresh();
    let type_id: i64 = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'humor' AND key = 'joke'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let own = kn::create_item(
        &mut conn,
        &ItemInput {
            title: "Mi chiste".into(),
            domain_id: "humor".into(),
            card_type_id: type_id,
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    import(&mut conn, &module_sel("humor", &["hu-02-structures"]));
    import(&mut conn, &module_sel("humor", &["hu-01-anatomy"]));
    let ids = crate::db::focus::domain_item_ids(&conn, "humor").unwrap();
    let uid = |conn: &Connection, id: i64| -> String {
        conn.query_row("SELECT uid FROM knowledge_item WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
    };
    assert_eq!(uid(&conn, ids[0]), "starter-core-hu-01-01");
    assert_eq!(uid(&conn, ids[7]), "starter-core-hu-02-01");
    assert_eq!(*ids.last().unwrap(), own);
    // Once a card of the second module is studied, its cards go first.
    study(&mut conn, &[ids[7]]);
    let ids = crate::db::focus::domain_item_ids(&conn, "humor").unwrap();
    assert_eq!(uid(&conn, ids[0]), "starter-core-hu-02-01");
    assert_eq!(uid(&conn, ids[7]), "starter-core-hu-01-01");
}

#[test]
fn new_cards_follow_the_order_of_the_current_pack_and_leave_lower_levels_for_last() {
    let mut conn = fresh();
    import(&mut conn, &module_sel("english", &["en-05-phrasal-1"]));
    import(&mut conn, &module_sel("english", &["en-03-present-past"]));
    import(&mut conn, &module_sel("english", &["en-02-core-verbs"]));
    // The order stored by an older version of the pack no longer counts.
    conn.execute_batch(
        "DROP TRIGGER starter_pack_item_no_update;
         UPDATE starter_pack_item SET module_order = 99 WHERE module_key = 'en-02-core-verbs';",
    )
    .unwrap();
    let modules = |conn: &Connection| -> Vec<String> {
        let mut keys: Vec<String> = crate::db::focus::domain_item_ids(conn, "english")
            .unwrap()
            .iter()
            .map(|id| {
                conn.query_row(
                    "SELECT module_key FROM starter_pack_item WHERE item_id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .unwrap()
            })
            .collect();
        keys.dedup();
        keys
    };
    assert_eq!(
        modules(&conn),
        ["en-02-core-verbs", "en-03-present-past", "en-05-phrasal-1"]
    );
    conn.execute(
        "INSERT INTO learning_goal (domain_id, skill_key, framework, current_level, target_level) VALUES ('english', NULL, 'cefr', 'B1', NULL)",
        [],
    )
    .unwrap();
    assert_eq!(
        modules(&conn),
        ["en-05-phrasal-1", "en-02-core-verbs", "en-03-present-past"]
    );
}

#[test]
fn the_same_page_cited_by_several_cards_is_one_source() {
    let mut conn = fresh();
    import(&mut conn, &module_sel("rhetoric", &["rh-04-fallacies"]));
    import(&mut conn, &module_sel("rhetoric", &["rh-09-fallacies-2"]));
    let (sources, citations): (i64, i64) = conn
        .query_row(
            "SELECT (SELECT count(*) FROM knowledge_source WHERE title = 'Wikipedia (es): Falacia'),
                    (SELECT count(*) FROM knowledge_item_source c JOIN knowledge_source s ON s.id = c.source_id
                     WHERE s.title = 'Wikipedia (es): Falacia')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(sources, 1);
    assert!(citations >= 14, "{citations}");
}

#[test]
fn bundled_sources_stay_apart_until_the_user_works_on_them() {
    use crate::db::sources::{self, SourceFilter, SourceScope};
    let mut conn = fresh();
    import(&mut conn, &module_sel("rhetoric", &["rh-04-fallacies"]));
    let list = |conn: &Connection, scope| {
        sources::list_sources(
            conn,
            &SourceFilter {
                scope: Some(scope),
                limit: Some(500),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let bundled = list(&conn, SourceScope::Bundled);
    assert!(!bundled.is_empty());
    assert!(list(&conn, SourceScope::Own).is_empty());

    // Their own source, a summary in a bundled one and a citation from their own card: all are theirs.
    let mut mine = bundled[0].source.input.clone();
    mine.base.title = "Aristóteles, Retórica".into();
    mine.base.url = String::new();
    sources::create_source(&mut conn, &mine).unwrap();
    let mut worked = bundled[0].source.input.clone();
    worked.summary = "Una lista de errores al razonar".into();
    sources::update_source(&mut conn, bundled[0].source.id, &worked).unwrap();
    let own = list(&conn, SourceScope::Own);
    assert_eq!(own.len(), 2);
    assert_eq!(list(&conn, SourceScope::Bundled).len(), bundled.len() - 1);
}

#[test]
fn areas_split_their_cards_in_three_parts() {
    let mut conn = fresh();
    import(&mut conn, &module_sel("history", &["hi-01-01"]));
    import(&mut conn, &module_sel("humor", &["hu-01-anatomy"]));
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM knowledge_item WHERE domain_id = 'history' ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    study(&mut conn, &ids[..2]);
    conn.execute(
        "UPDATE knowledge_item SET status = 'retrieved' WHERE id = ?1",
        [ids[0]],
    )
    .unwrap();
    conn.execute(
        "UPDATE knowledge_item SET archived_at = '2026-12-02T00:00:00Z' WHERE id = ?1",
        [ids[2]],
    )
    .unwrap();
    let areas = crate::db::knowledge_search::library_areas(&conn).unwrap();
    assert_eq!(
        areas
            .iter()
            .map(|a| a.domain_id.as_str())
            .collect::<Vec<_>>(),
        ["history", "humor"]
    );
    assert_eq!(
        (areas[0].total, areas[0].remembered, areas[0].in_progress),
        (ids.len() as u32 - 1, 1, 1)
    );
    assert_eq!((areas[1].remembered, areas[1].in_progress), (0, 0));
}

#[test]
fn bundled_cards_are_not_cards_the_user_created() {
    use crate::db::analytics::domain_analytics;
    use crate::domain::analytics::{model::IndicatorValue, period::Period};
    use crate::domain::goals::{GoalInput, Measure, MeasureKind};
    let mut conn = fresh();
    let created = |c: &Connection| {
        let a = domain_analytics(c, "humor", Period::D7, Some(0)).unwrap();
        a.groups
            .iter()
            .flat_map(|g| &g.indicators)
            .find_map(|i| match (&i.value, i.key.as_str()) {
                (IndicatorValue::Count { current, .. }, "captured") => Some(*current),
                _ => None,
            })
            .unwrap_or(0)
    };
    let goal = crate::db::goals::save_goal(
        &mut conn,
        None,
        &GoalInput {
            domain_id: "humor".into(),
            title: "Crear 30 premisas".into(),
            start_level: String::new(),
            target_value: 30,
            unit: "premisas".into(),
            deadline_on: None,
            priority: 2,
            measure_kind: MeasureKind::CardsCreated,
            measure: Measure {
                card_type_key: Some("premise".into()),
                ..Default::default()
            },
            started_on: Some("2020-01-01".into()),
            milestones: vec![],
            card_ids: vec![],
            skill_keys: vec![],
        },
        None,
    )
    .unwrap();
    import(&mut conn, &module_sel("humor", &["hu-01-anatomy"]));
    let progress = |c: &Connection| {
        crate::db::goals::get_goal(c, goal.id, None)
            .unwrap()
            .progress
            .current
    };
    assert_eq!((created(&conn), progress(&conn)), (0, 0));

    let card_type_id = conn
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id = 'humor' AND key = 'premise'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    kn::create_item(
        &mut conn,
        &ItemInput {
            title: "Mi premisa".into(),
            domain_id: "humor".into(),
            card_type_id,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((created(&conn), progress(&conn)), (1, 1));
}
