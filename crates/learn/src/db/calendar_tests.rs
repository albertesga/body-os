use super::*;
use crate::db::{self, goals as gl, knowledge as kn};
use crate::domain::goals::{GoalInput, Measure, MeasureKind};
use crate::domain::knowledge::ItemInput;
use crate::domain::review::SECS_PER_DAY;

fn fresh() -> Connection {
    db::open_in_memory().unwrap()
}

fn entry(date: &str, minutes: u32) -> EntryInput {
    EntryInput {
        kind_key: "focus".into(),
        domain_id: Some("english".into()),
        title: "Repaso de expresiones".into(),
        planned_on: date.into(),
        start_time: None,
        planned_minutes: minutes,
        linked_kind: None,
        linked_id: None,
        notes: String::new(),
    }
}

fn day_str(offset_days: i64) -> String {
    let c = fresh();
    let (_, today, _) = today_string(&c, Some(0)).unwrap();
    local_date_string(today + offset_days)
}

fn study_all_week(c: &Connection, minutes: i64) {
    for d in 0..7 {
        c.execute("INSERT OR REPLACE INTO weekly_availability (day_of_week, is_study_day, available_minutes) VALUES (?1, 1, ?2)", params![d, minutes]).unwrap();
    }
}

fn cal(c: &Connection, from: &str, to: &str) -> Calendar {
    get_calendar(c, from, to, Some(0)).unwrap()
}

#[test]
fn registry_has_the_four_types_and_walk_talk_is_plannable_but_not_launchable() {
    let mut c = fresh();
    let kinds = list_kinds(&c).unwrap();
    assert_eq!(
        kinds.iter().map(|k| k.key.as_str()).collect::<Vec<_>>(),
        vec!["focus", "video", "walk_talk", "practice"]
    );
    let mut e = entry(&day_str(1), 30);
    e.kind_key = "walk_talk".into();
    create_entry(&mut c, &e, "manual").unwrap();
    let cal = cal(&c, &day_str(0), &day_str(3));
    let it = cal.items.iter().find(|i| i.kind == "walk_talk").unwrap();
    assert!(!it.launchable);
}

#[test]
fn a_new_kind_needs_no_schema_change() {
    let mut c = fresh();
    c.execute("INSERT INTO calendar_entry_kind (key, label, launch_screen, launchable) VALUES ('audio_review', 'Repaso de audio', 'audio', 0)", []).unwrap();
    let mut e = entry(&day_str(1), 20);
    e.kind_key = "audio_review".into();
    assert!(create_entry(&mut c, &e, "manual").is_ok());
    e.kind_key = "nope".into();
    assert!(create_entry(&mut c, &e, "manual").is_err());
}

#[test]
fn session_max_is_enforced_with_a_split_offer_and_is_configurable() {
    let mut c = fresh();
    let err = create_entry(&mut c, &entry(&day_str(1), 60), "manual")
        .unwrap_err()
        .to_string();
    assert!(err.contains("45 min") && err.contains("30+30"), "{err}");
    set_session_max(&c, 90).unwrap();
    assert!(create_entry(&mut c, &entry(&day_str(1), 60), "manual").is_ok());
    assert!(set_session_max(&c, 2).is_err());
}

#[test]
fn a_mixed_day_shows_planned_done_and_derived_items_with_types_and_states() {
    let mut c = fresh();
    let today = day_str(0);
    create_entry(&mut c, &entry(&today, 30), "manual").unwrap();
    c.execute(
        "INSERT INTO focus_session (domain_id, origin, planned_minutes, status, started_at, ended_at, active_seconds)
         VALUES ('english', 'domain', 25, 'completed', ?1, ?1, 1500)",
        [format!("{today}T10:00:00.000Z")],
    )
    .unwrap();
    let g = gl::save_goal(
        &mut c,
        None,
        &GoalInput {
            domain_id: "history".into(),
            title: "Explicar 20 acontecimientos".into(),
            start_level: String::new(),
            target_value: 20,
            unit: "x".into(),
            deadline_on: Some(today.clone()),
            priority: 2,
            measure_kind: MeasureKind::CardsCreated,
            measure: Measure::default(),
            started_on: None,
            milestones: vec![],
            card_ids: vec![],
            skill_keys: vec![],
        },
        Some(0),
    )
    .unwrap();
    let out = cal(&c, &today, &today);
    let kinds: Vec<_> = out
        .items
        .iter()
        .map(|i| (i.kind.as_str(), i.source.as_str()))
        .collect();
    assert!(kinds.contains(&("focus", "planned")));
    assert!(kinds.contains(&("focus", "done")));
    assert!(out
        .items
        .iter()
        .any(|i| i.kind == "goal_deadline" && i.linked_id == Some(g.id)));
    assert_eq!(out.days.len(), 1);
}

#[test]
fn reviews_are_counted_per_day_and_overdue_ones_appear_once_today() {
    let mut c = fresh();
    let t: i64 = c
        .query_row(
            "SELECT id FROM knowledge_card_type WHERE domain_id='english' AND key='word'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let item = kn::create_item(
        &mut c,
        &ItemInput {
            title: "w".into(),
            domain_id: "english".into(),
            card_type_id: t,
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let prompt = |due: &str, tpl: &str| {
        c.execute("INSERT INTO retrieval_prompt (item_id, template_key, knowledge_state, question_type, prompt, scheduler) VALUES (?1, NULL, 'meaning_recall', 'free_recall', ?2, 'fsrs')", params![item, tpl]).unwrap();
        let id = c.last_insert_rowid();
        c.execute(
            "INSERT INTO review_schedule (prompt_id, phase, due_at) VALUES (?1, 'review', ?2)",
            params![id, due],
        )
        .unwrap();
    };
    let now = db_now(&c).unwrap();
    let iso = |days: i64| crate::domain::review::iso_from_secs(now + days * SECS_PER_DAY);
    prompt(&iso(-9), "a");
    prompt(&iso(-3), "b");
    prompt(&iso(2), "c");
    let out = cal(&c, &day_str(-10), &day_str(5));
    let reviews: Vec<_> = out.items.iter().filter(|i| i.kind == "review").collect();
    assert_eq!(reviews.len(), 2, "overdue merged on today + one future day");
    let overdue = reviews.iter().find(|i| i.status == "overdue").unwrap();
    assert_eq!(
        (overdue.count, overdue.date.as_str()),
        (Some(2), day_str(0).as_str())
    );
    assert!(reviews
        .iter()
        .any(|i| i.status == "due" && i.count == Some(1)));
}

#[test]
fn a_missed_entry_stays_in_the_past_neutrally_and_does_not_reach_today() {
    let mut c = fresh();
    let id = create_entry(&mut c, &entry(&day_str(-1), 30), "manual").unwrap();
    let out = cal(&c, &day_str(-1), &day_str(0));
    let it = out.items.iter().find(|i| i.entry_id == Some(id)).unwrap();
    assert!(it.not_done && it.date == day_str(-1));
    assert!(out
        .items
        .iter()
        .all(|i| i.date != day_str(0) || i.entry_id != Some(id)));
}

#[test]
fn auto_reschedule_goes_to_the_next_study_day_with_room_skipping_rest_days() {
    let mut c = fresh();
    study_all_week(&c, 60);
    let id = create_entry(&mut c, &entry(&day_str(-1), 30), "manual").unwrap();
    add_rest_day(&c, &day_str(0), "descanso").unwrap();
    assert_eq!(move_entry(&mut c, id, None, Some(0)).unwrap(), day_str(1));
    // Fill tomorrow: the next auto-move from tomorrow skips to the day after.
    create_entry(&mut c, &entry(&day_str(2), 45), "manual").unwrap();
    let id2 = create_entry(&mut c, &entry(&day_str(1), 30), "manual").unwrap();
    assert_eq!(move_entry(&mut c, id2, None, Some(0)).unwrap(), day_str(3));
}

#[test]
fn moves_and_status_changes_keep_a_history() {
    let mut c = fresh();
    study_all_week(&c, 90);
    let id = create_entry(&mut c, &entry(&day_str(1), 30), "manual").unwrap();
    move_entry(&mut c, id, Some(&day_str(3)), Some(0)).unwrap();
    move_entry(&mut c, id, Some(&day_str(5)), Some(0)).unwrap();
    set_entry_status(&mut c, id, "skipped", "").unwrap();
    let ev = entry_events(&c, id).unwrap();
    assert_eq!(
        ev.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(),
        vec!["skip", "move", "move", "create"]
    );
    assert_eq!(ev[1].from_on.as_deref(), Some(day_str(3).as_str()));
    assert!(c
        .execute("UPDATE calendar_entry_event SET note = 'x'", [])
        .is_err());
    assert!(c.execute("DELETE FROM calendar_entry", []).is_err());
}

#[test]
fn discarded_entries_disappear_and_deferred_ones_are_labelled() {
    let mut c = fresh();
    let a = create_entry(&mut c, &entry(&day_str(1), 30), "manual").unwrap();
    let b = create_entry(&mut c, &entry(&day_str(1), 30), "manual").unwrap();
    set_entry_status(&mut c, a, "discarded", "").unwrap();
    set_entry_status(&mut c, b, "deferred", "").unwrap();
    let out = cal(&c, &day_str(1), &day_str(1));
    assert!(out.items.iter().all(|i| i.entry_id != Some(a)));
    let it = out.items.iter().find(|i| i.entry_id == Some(b)).unwrap();
    assert!(it.kind_label.contains("aplazada") && it.status == "deferred");
    assert!(set_entry_status(&mut c, b, "bogus", "").is_err());
}

#[test]
fn rest_days_are_flagged_and_removable() {
    let mut c = fresh();
    study_all_week(&c, 60);
    add_rest_day(&c, &day_str(2), "Navidad").unwrap();
    let out = cal(&c, &day_str(1), &day_str(3));
    assert!(
        !out.days[1].is_study_day
            && out.days[1].is_rest_day
            && out.days[1].rest_reason == "Navidad"
    );
    assert!(out.days[0].is_study_day);
    remove_rest_day(&c, &day_str(2)).unwrap();
    assert!(cal(&c, &day_str(2), &day_str(2)).days[0].is_study_day);
    assert!(add_rest_day(&c, "2026-13-40", "").is_err());
    let _ = &mut c;
}

#[test]
fn postponed_captures_show_as_deferred() {
    let c = fresh();
    c.execute("INSERT INTO capture_record (content, status, postponed_until) VALUES ('idea para mañana', 'postponed', ?1)", [format!("{}T09:00:00.000Z", day_str(2))]).unwrap();
    let out = cal(&c, &day_str(0), &day_str(4));
    let it = out
        .items
        .iter()
        .find(|i| i.kind == "deferred_capture")
        .unwrap();
    assert_eq!(
        (it.date.as_str(), it.status.as_str()),
        (day_str(2).as_str(), "deferred")
    );
}

#[test]
fn range_is_validated() {
    let c = fresh();
    assert!(get_calendar(&c, "2026-12-10", "2026-12-01", Some(0)).is_err());
    assert!(get_calendar(&c, "2026-01-01", "2026-12-31", Some(0)).is_err());
}
