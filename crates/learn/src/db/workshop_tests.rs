use super::*;
use crate::db::calendar::set_session_max;
use crate::db::study_week::{block, save_block, BlockInput, BlockStatus};
use crate::db::{self, starter_pack};
use crate::domain::historical_date::iso_day_number;
use crate::domain::review::local_date_string;

const MUSIC: &str = "core-music-production";

fn fresh() -> Connection {
    let c = db::open_in_memory().unwrap();
    c.execute_batch(
        "UPDATE learning_budget SET daily_minutes = 15, weekly_minutes = 75;
         UPDATE weekly_availability SET is_study_day = 1, available_minutes = 15;
         INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format, priority_rank)
         VALUES ('english', 1, 75, 'focus', 1), ('core-music-production', 1, 0, 'focus', 2);",
    )
    .unwrap();
    c
}

fn go(c: &mut Connection, id: i64, kind: &str) -> WorkshopRun {
    let position = focus::get_session(c, id).unwrap().current_position;
    let position = position.filter(|_| kind != "pause" && kind != "resume");
    record(
        c,
        &EventInput {
            session_id: id,
            kind: kind.into(),
            position,
        },
    )
    .unwrap()
}

/// Watches the video, practises and ends.
fn whole(c: &mut Connection, key: &str, note: &str) -> WorkshopEnd {
    let id = start(c, MUSIC, key).unwrap().session.id;
    go(c, id, "stage_complete");
    go(c, id, "stage_complete");
    save(
        c,
        &WorkshopSaveInput {
            session_id: id,
            steps: vec![0],
            note: note.into(),
        },
    )
    .unwrap();
    finish(c, id, None, Some(0)).unwrap()
}

fn next(c: &mut Connection) -> String {
    view(c, MUSIC, None).unwrap().module_key
}

#[test]
fn every_workshop_has_its_video_and_leaves_time_to_practise() {
    let c = fresh();
    let pack = pack_for(MUSIC).unwrap();
    let mut videos = BTreeSet::new();
    for m in &pack.modules {
        let w = m.workshop.as_ref().unwrap();
        let v = video(&c, &w.video).unwrap();
        let v = v.unwrap_or_else(|| panic!("{}: sin vídeo {}", m.key, w.video));
        assert!(videos.insert(v.key.clone()), "{}: vídeo repetido", m.key);
        let (watch, practice, close) = split(Some(&v));
        assert_eq!(Some(watch), v.minutes, "{}", m.key);
        assert_eq!(watch + practice + close, MINUTES);
        assert!(practice >= PRACTICE_MIN, "{}", m.key);
        assert_eq!(module_of(MUSIC, &objective(m)), Some(m.key.clone()));
    }
    assert_eq!(split(None), (VIDEO_MINUTES, 40, CLOSE_MINUTES));
    let blocks: BTreeSet<_> = pack.modules.iter().map(|m| m.era.clone()).collect();
    // First steps, eight songs, mixing and mastering.
    assert_eq!(blocks.len(), 11);
}

#[test]
fn devices_that_not_every_edition_has_come_with_an_alternative() {
    for m in &pack_for(MUSIC).unwrap().modules {
        let w = m.workshop.as_ref().unwrap();
        let steps = w.steps.join(" ");
        if ["Operator", "Wavetable", "Meld", "Sampler", "Euclidean"]
            .iter()
            .any(|d| steps.contains(d))
        {
            assert!(w.alternative.is_some(), "{}", m.key);
        }
    }
}

#[test]
fn a_session_goes_from_the_video_to_the_practice_and_the_close() {
    let mut c = fresh();
    let v = view(&mut c, MUSIC, None).unwrap();
    assert_eq!((v.module_key.as_str(), v.order, v.total), ("mp-01", 1, 60));
    assert!(v.open.is_none() && !v.done && v.previous.is_none());
    let r = start(&mut c, MUSIC, "mp-01").unwrap();
    let parts: Vec<_> = r.session.stages.iter().map(|s| s.stage.as_str()).collect();
    assert_eq!(parts, ["input", "application", "reflection"]);
    let minutes: u32 = r.session.stages.iter().map(|s| s.planned_minutes).sum();
    assert_eq!(minutes, 60);
    // Its cards join the library, and nothing else does.
    let cards: i64 = c
        .query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cards, 3);
}

#[test]
fn coming_back_halfway_keeps_the_part_the_steps_and_the_note() {
    let mut c = fresh();
    let id = start(&mut c, MUSIC, "mp-01").unwrap().session.id;
    go(&mut c, id, "stage_complete");
    save(
        &c,
        &WorkshopSaveInput {
            session_id: id,
            steps: vec![2, 0],
            note: "Nocturna\n\n124 bpm".into(),
        },
    )
    .unwrap();
    // The practice is done in Live and the app stopped the clock.
    go(&mut c, id, "pause");
    let open = view(&mut c, MUSIC, None).unwrap().open.unwrap();
    assert_eq!(open.steps, [0, 2]);
    assert_eq!(open.note, "Nocturna\n\n124 bpm");
    assert_eq!(open.session.current_position, Some(1));
    assert_eq!(start(&mut c, MUSIC, "mp-01").unwrap().session.id, id);
    // Pausing twice does nothing, and going on starts the clock again.
    assert_eq!(go(&mut c, id, "pause").session.status, "paused");
    let r = go(&mut c, id, "stage_complete");
    assert_eq!(
        (r.session.status.as_str(), r.session.current_position),
        ("active", Some(2))
    );
    let e = save(
        &c,
        &WorkshopSaveInput {
            session_id: id,
            steps: vec![40],
            note: String::new(),
        },
    );
    assert!(matches!(e, Err(AppError::Validation { .. })));
}

#[test]
fn the_path_moves_on_with_the_practices_done_and_in_order() {
    let mut c = fresh();
    // Watching the video is not enough.
    let id = start(&mut c, MUSIC, "mp-01").unwrap().session.id;
    go(&mut c, id, "stage_complete");
    go(&mut c, id, "stage_skip");
    assert!(!finish(&mut c, id, None, Some(0)).unwrap().done);
    assert_eq!(next(&mut c), "mp-01");
    for n in 1..=5 {
        let e = whole(&mut c, &format!("mp-0{n}"), "");
        assert!(e.done && !e.result.is_empty());
        assert_eq!(e.next.unwrap().module_key, format!("mp-0{}", n + 1));
    }
    let v = view(&mut c, MUSIC, None).unwrap();
    assert_eq!(v.title, "Ritmo de techno");
    assert!(v.block.starts_with("Canción 1"));
    // Any other can be done, and the next one stays.
    whole(&mut c, "mp-30", "");
    let path = starter_pack::get_path(&c).unwrap();
    let music = path.domains.iter().find(|d| d.domain_id == MUSIC).unwrap();
    assert_eq!(music.next.as_ref().unwrap().key, "mp-06");
    let done: Vec<_> = music
        .modules
        .iter()
        .filter(|m| m.workshop.as_ref().unwrap().done)
        .map(|m| m.key.as_str())
        .collect();
    assert_eq!(done, ["mp-01", "mp-02", "mp-03", "mp-04", "mp-05", "mp-30"]);
    // An archived topic does not stop a session from being repeated.
    c.execute(
        "UPDATE knowledge_topic SET archived_at = datetime('now')",
        [],
    )
    .unwrap();
    assert!(view(&mut c, MUSIC, Some("mp-01")).unwrap().done);
    assert!(whole(&mut c, "mp-01", "").done);
}

#[test]
fn each_session_shows_what_was_written_in_the_song() {
    let mut c = fresh();
    whole(&mut c, "mp-05", "De los primeros pasos");
    assert_eq!(view(&mut c, MUSIC, Some("mp-06")).unwrap().previous, None);
    whole(&mut c, "mp-06", "Nocturna, 130 bpm, la menor");
    whole(&mut c, "mp-07", "  ");
    for key in ["mp-07", "mp-08"] {
        let p = view(&mut c, MUSIC, Some(key)).unwrap().previous.unwrap();
        assert_eq!(p.title, "Ritmo de techno");
        assert_eq!(p.text, "Nocturna, 130 bpm, la menor");
    }
}

#[test]
fn only_one_session_is_open_at_a_time() {
    let mut c = fresh();
    start(&mut c, MUSIC, "mp-03").unwrap();
    assert_eq!(next(&mut c), "mp-03");
    let v = view(&mut c, MUSIC, Some("mp-01")).unwrap();
    assert!(v.open.is_none());
    assert_eq!(v.other_open.unwrap().module_key, "mp-03");
    let e = start(&mut c, MUSIC, "mp-01");
    assert!(matches!(e, Err(AppError::Conflict(_))));
    assert!(matches!(
        view(&mut c, "english", None),
        Err(AppError::NotFound(_))
    ));
    assert!(view(&mut c, MUSIC, Some("mp-99")).is_err());
}

#[test]
fn it_is_planned_with_its_hour_and_closed_from_the_week() {
    let mut c = fresh();
    set_session_max(&c, 45).unwrap();
    let today: String = c.query_row("SELECT date('now')", [], |r| r.get(0)).unwrap();
    let plan = |domain: &str| BlockInput {
        id: None,
        domain_id: Some(domain.into()),
        date: today.clone(),
        start_time: Some("20:00".into()),
        minutes: 60,
    };
    assert!(save_block(&mut c, &plan("english")).is_err());
    let b = save_block(&mut c, &plan(MUSIC)).unwrap();
    assert_eq!(b.minutes, 60);
    // Going over its cards is not the practice.
    let review = |c: &mut Connection| {
        let cards = |minutes| lesson::LessonInput {
            domain_id: MUSIC.into(),
            module_key: Some("mp-01".into()),
            minutes,
            seed: 1,
            audio: false,
            utc_offset_minutes: Some(0),
        };
        let id = lesson::start(c, &cards(5)).unwrap().session_id;
        lesson::finish(c, id, Some(0)).unwrap();
        study_week::close_block(c, None, id, Some(0)).unwrap()
    };
    assert_eq!(review(&mut c), None);
    assert_eq!(block(&c, b.id).unwrap().status, BlockStatus::Pending);
    // Without the practice it is still pending.
    let id = start(&mut c, MUSIC, "mp-01").unwrap().session.id;
    finish(&mut c, id, Some(b.id), Some(0)).unwrap();
    assert_eq!(block(&c, b.id).unwrap().status, BlockStatus::Pending);
    let id = start(&mut c, MUSIC, "mp-01").unwrap().session.id;
    go(&mut c, id, "stage_complete");
    go(&mut c, id, "stage_complete");
    assert!(finish(&mut c, id, None, Some(9_000)).is_err());
    finish(&mut c, id, None, Some(0)).unwrap();
    assert_eq!(block(&c, b.id).unwrap().status, BlockStatus::Done);
    // Its hour does not take the short study of the day away.
    c.execute(
        "INSERT INTO focus_session (domain_id, origin, objective, planned_minutes, status, started_at, ended_at, active_seconds)
         SELECT domain_id, 'domain', objective, 60, 'completed', started_at, ended_at, 3600 FROM focus_session WHERE id = ?1",
        [id],
    )
    .unwrap();
    let spent = crate::db::planning::spent_today(&c, Some(0)).unwrap();
    assert!(spent >= 60);
    let plan = lesson::today(&c, Some(0)).unwrap();
    assert_eq!(plan.suggested_domain_id.as_deref(), Some("english"));
}

#[test]
fn the_shared_study_neither_proposes_nor_counts_it() {
    let mut c = fresh();
    let day = iso_day_number(
        &c.query_row::<String, _, _>("SELECT date('now')", [], |r| r.get(0))
            .unwrap(),
    )
    .unwrap();
    // 1970-01-01 was a Thursday.
    let monday = day + 7 - (day + 3).rem_euclid(7);
    let date = local_date_string(monday);
    let before = study_week::week_needs(&c, &date, Some(0)).unwrap();
    assert!(before.domains.iter().all(|d| d.domain_id == "english"));
    save_block(
        &mut c,
        &BlockInput {
            id: None,
            domain_id: Some(MUSIC.into()),
            date: date.clone(),
            start_time: None,
            minutes: 60,
        },
    )
    .unwrap();
    let after = study_week::week_needs(&c, &date, Some(0)).unwrap();
    assert_eq!(before.days.len(), after.days.len());
    assert_eq!(before.days[0].free_minutes, after.days[0].free_minutes);
}

#[test]
fn the_daily_session_does_not_add_cards_ahead_of_the_workshop() {
    let mut c = fresh();
    let t = lesson::today(&c, Some(0)).unwrap();
    let music = t.domains.iter().find(|d| d.domain_id == MUSIC).unwrap();
    assert_eq!(music.workshop.as_ref().unwrap().title, "Conoce Live");
    let english = t.domains.iter().find(|d| d.domain_id == "english").unwrap();
    assert!(english.workshop.is_none());
    let study = lesson::start(
        &mut c,
        &lesson::LessonInput {
            domain_id: MUSIC.into(),
            module_key: None,
            minutes: 15,
            seed: 1,
            audio: false,
            utc_offset_minutes: Some(0),
        },
    );
    assert!(study.is_err());
    let cards: i64 = c
        .query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cards, 0);
}

#[test]
fn notes_changed_by_hand_are_still_read() {
    assert_eq!(read_notes("Mi nota"), (vec![], "Mi nota".into()));
    assert_eq!(
        read_notes("Pasos hechos: ninguno\n\nA"),
        (vec![], "A".into())
    );
    assert_eq!(
        read_notes("Pasos hechos: 2, x, 0"),
        (vec![1], String::new())
    );
    assert_eq!(
        read_notes(&write_notes(&[3, 1], "a\nb")),
        (vec![1, 3], "a\nb".into())
    );
}

#[test]
fn a_session_done_with_the_previous_syllabus_still_counts() {
    let mut c = fresh();
    // While it is open: a completed session cannot be edited.
    let id = start(&mut c, MUSIC, "mp-06").unwrap().session.id;
    let renamed = c
        .execute(
            "UPDATE focus_session SET objective = replace(objective, 'Ritmo de techno', 'Ritmo de house') WHERE id = ?1",
            [id],
        )
        .unwrap();
    assert_eq!(renamed, 1);
    go(&mut c, id, "stage_complete");
    go(&mut c, id, "stage_complete");
    save(
        &c,
        &WorkshopSaveInput {
            session_id: id,
            steps: vec![0],
            note: "Nocturna, 124 bpm, la menor".into(),
        },
    )
    .unwrap();
    assert!(finish(&mut c, id, None, Some(0)).unwrap().done);
    // Its topic and one of its cards had another name too.
    c.execute_batch(
        "UPDATE knowledge_topic SET name = '06 · Ritmo de house', norm_name = '06 · ritmo de house'
          WHERE name LIKE '06 · %';
         UPDATE knowledge_item SET title = 'House', uid = uid || '-old' WHERE title = 'Techno';",
    )
    .unwrap();
    let cards = |c: &Connection| -> i64 {
        c.query_row(
            "SELECT count(*) FROM knowledge_item WHERE archived_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    let before = cards(&c);
    assert!(before > 0);
    assert!(view(&mut c, MUSIC, Some("mp-06")).unwrap().done);
    let p = view(&mut c, MUSIC, Some("mp-07"))
        .unwrap()
        .previous
        .unwrap();
    assert_eq!(p.text, "Nocturna, 124 bpm, la menor");
    for n in 1..=5 {
        whole(&mut c, &format!("mp-0{n}"), "");
    }
    assert_eq!(next(&mut c), "mp-07");
    // Repeating it does not take the old card away.
    whole(&mut c, "mp-06", "");
    assert!(cards(&c) >= before);
    let kept: i64 = c
        .query_row(
            "SELECT count(*) FROM knowledge_item WHERE title = 'House' AND archived_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
}
