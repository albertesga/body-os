//! What the last weeks of study were like, domain by domain. There is no total and no grade:
//! time, what was remembered and what was used are different things.
use rusqlite::{params, Connection};
use serde::Serialize;
use ts_rs::TS;

use super::analytics::{within, FROM_MEMORY, MIN_OBSERVATIONS, STANDING};
use super::knowledge_search::library_areas;
use super::review::db_now;
use crate::error::AppResult;

/// Days it looks back.
pub const DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct DomainProgress {
    pub domain_id: String,
    pub name: String,
    /// Active minutes of finished sessions, of study and of video.
    pub study_minutes: u32,
    /// Answers given without seeing the answer, and how many were right.
    pub asked: u32,
    pub recalled: u32,
    /// There are enough answers to say something about them.
    pub enough: bool,
    /// Times something was written, said or used in real life.
    pub used: u32,
    /// Cards remembered at least once, ever, and the cards of the library.
    pub cards_known: u32,
    pub cards: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "learn/")]
pub struct Progress {
    pub days: u32,
    /// Answers below which there is no conclusion.
    pub min_answers: u32,
    pub domains: Vec<DomainProgress>,
}

/// Practice where the user produces something.
const PRODUCTION: &str = "('ge_application','en_productive','en_written','en_oral','rh_written','rh_oral','hu_ideas','hu_delivery')";

/// Whether the user has produced something with the card, and it was not a miss. The last verdict
/// of an attempt is the one that counts, as in `progress`.
pub(crate) fn was_used(conn: &Connection, item_id: i64) -> AppResult<bool> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM practice_attempt p
             WHERE p.dimension_key IN {PRODUCTION} AND ifnull(p.outcome, '') <> 'fail'
               AND EXISTS (SELECT 1 FROM json_each(p.item_ids_json) j WHERE j.value = ?1)
               AND NOT EXISTS (SELECT 1 FROM practice_attempt r WHERE r.repeats_attempt_id = p.id
                 AND julianday(r.occurred_at) - julianday(p.occurred_at) < 10.0 / 1440))"
        ),
        [item_id],
        |r| r.get(0),
    )?)
}

pub fn progress(conn: &Connection) -> AppResult<Progress> {
    progress_at(conn, db_now(conn)?)
}

pub fn progress_at(conn: &Connection, now: i64) -> AppResult<Progress> {
    // Up to and including this second.
    let (from, to) = (now - DAYS * 86_400, now + 1);
    let count = |sql: &str, domain: &str| -> AppResult<u32> {
        Ok(conn.query_row(sql, params![from, to, domain], |r| r.get(0))?)
    };
    let minutes = |table: &str| {
        format!(
            "SELECT ifnull(sum(active_seconds), 0) FROM {table}
             WHERE status = 'completed' AND domain_id = ?3 AND {}",
            within("ended_at")
        )
    };
    let answers = |what: &str| {
        format!(
            "SELECT {what} FROM review_log l JOIN knowledge_item i ON i.id = l.item_id
             WHERE {STANDING} AND {FROM_MEMORY} AND i.domain_id = ?3 AND {}",
            within("l.reviewed_at")
        )
    };
    // Changing a verdict saves the attempt again right after it: it is the same use.
    let produced = format!(
        "SELECT count(*) FROM practice_attempt p
         WHERE p.domain_id = ?3 AND p.dimension_key IN {PRODUCTION} AND ifnull(p.outcome, '') <> 'fail'
           AND NOT EXISTS (SELECT 1 FROM practice_attempt r WHERE r.repeats_attempt_id = p.id
             AND julianday(r.occurred_at) - julianday(p.occurred_at) < 10.0 / 1440)
           AND {}",
        within("p.occurred_at")
    );
    let applied = format!(
        "SELECT count(*) FROM knowledge_application a JOIN knowledge_item i ON i.id = a.item_id
         WHERE i.domain_id = ?3 AND {}
           AND a.id NOT IN (SELECT corrects_id FROM knowledge_application WHERE corrects_id IS NOT NULL)",
        within("a.occurred_on")
    );
    let selected: Vec<(String, String)> = conn
        .prepare(
            "SELECT d.id, d.name FROM user_domain_config c JOIN learning_domain d ON d.id = c.domain_id
             WHERE c.is_selected = 1 AND d.archived_at IS NULL
             ORDER BY c.priority_rank IS NULL, c.priority_rank, d.sort_order, d.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let areas = library_areas(conn)?;
    let mut domains = vec![];
    for (id, name) in selected {
        let (cards_known, cards) = areas
            .iter()
            .find(|a| a.domain_id == id)
            .map_or((0, 0), |a| (a.remembered, a.total));
        let seconds =
            count(&minutes("focus_session"), &id)? + count(&minutes("video_session"), &id)?;
        let asked = count(&answers("count(*)"), &id)?;
        domains.push(DomainProgress {
            study_minutes: (seconds + 30) / 60,
            asked,
            recalled: count(&answers("ifnull(sum(l.outcome = 'success'), 0)"), &id)?,
            enough: asked >= MIN_OBSERVATIONS,
            used: count(&produced, &id)? + count(&applied, &id)?,
            cards_known,
            cards,
            name,
            domain_id: id,
        });
    }
    Ok(Progress {
        days: DAYS as u32,
        min_answers: MIN_OBSERVATIONS,
        domains,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::db::knowledge::create_item;
    use crate::db::lesson::{add_all_modules, finish, start, LessonInput};
    use crate::db::methodology::load_valid_registry;
    use crate::db::open_in_memory;
    use crate::db::practice::submit_attempt;
    use crate::db::review::{correct_review, record_review_at};
    use crate::domain::exercise_format::Record;

    fn db() -> Connection {
        let c = open_in_memory().unwrap();
        c.execute_batch(
            "UPDATE user_profile SET onboarding_completed_at = '2026-12-10T00:00:00.000Z';
             UPDATE learning_budget SET daily_minutes = 15, weekly_minutes = 75, max_new_concepts = 10;
             INSERT OR REPLACE INTO user_domain_config (domain_id, is_selected, weekly_minutes, preferred_format, priority_rank)
             VALUES ('english', 1, 40, 'focus', 2), ('history', 1, 35, 'focus', 1);",
        )
        .unwrap();
        c
    }

    fn of(c: &Connection, id: &str) -> DomainProgress {
        let p = progress(c).unwrap();
        p.domains.into_iter().find(|d| d.domain_id == id).unwrap()
    }

    #[test]
    fn adding_every_topic_is_not_progress() {
        let mut c = db();
        add_all_modules(&mut c).unwrap();
        let p = progress(&c).unwrap();
        let order: Vec<_> = p.domains.iter().map(|d| d.domain_id.as_str()).collect();
        assert_eq!(order, ["history", "english"]);
        for d in p.domains {
            assert!(d.cards > 100 && !d.enough);
            assert_eq!(
                (d.study_minutes, d.asked, d.recalled, d.used, d.cards_known),
                (0, 0, 0, 0, 0)
            );
        }
    }

    /// Recognising is not remembering, and a corrected answer counts once.
    #[test]
    fn it_counts_answers_from_memory_once() {
        let mut c = db();
        let run = start(
            &mut c,
            &LessonInput {
                domain_id: "english".into(),
                module_key: None,
                minutes: 12,
                seed: 7,
                audio: false,
                utc_offset_minutes: Some(0),
            },
        )
        .unwrap();
        let now = db_now(&c).unwrap();
        let mut last = 0;
        let (mut asked, mut wrong) = (0, 0);
        for s in &run.steps {
            let Record::Review { prompt_id } = s.record else {
                continue;
            };
            let state: String = c
                .query_row(
                    "SELECT knowledge_state FROM retrieval_prompt WHERE id = ?1",
                    [prompt_id],
                    |r| r.get(0),
                )
                .unwrap();
            let memory = state != "recognition";
            let rating = if memory && wrong == 0 { 1 } else { 3 };
            let input = json!({"promptId": prompt_id, "rating": rating, "origin": "focus", "focusSessionId": run.session_id});
            let r = record_review_at(&mut c, &serde_json::from_value(input).unwrap(), now).unwrap();
            if memory {
                asked += 1;
                if rating == 1 {
                    wrong += 1;
                    last = r.review_id;
                }
            }
        }
        assert!(asked > 1);
        let p = of(&c, "english");
        assert_eq!((p.asked, p.recalled), (asked, asked - 1));
        correct_review(&mut c, last, 3).unwrap();
        let p = of(&c, "english");
        assert_eq!((p.asked, p.recalled), (asked, asked));
        assert_eq!(p.enough, asked >= MIN_OBSERVATIONS);
        assert_eq!(of(&c, "history").asked, 0);

        finish(&mut c, run.session_id, Some(0)).unwrap();
        assert_eq!(of(&c, "english").study_minutes, 0, "it took no time");
        c.execute_batch(
            "INSERT INTO focus_session (domain_id, origin, planned_minutes, status, active_seconds, started_at, ended_at)
             VALUES ('english', 'domain', 12, 'completed', 420, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-7 minutes'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        )
        .unwrap();
        assert_eq!(of(&c, "english").study_minutes, 7);
        // A month later it is no longer recent.
        let later = progress_at(&c, now + (DAYS + 1) * 86_400).unwrap();
        assert!(later
            .domains
            .iter()
            .all(|d| d.asked == 0 && d.study_minutes == 0));
    }

    #[test]
    fn it_counts_each_use_once() {
        let mut c = db();
        let phrase = c
            .query_row(
                "SELECT id FROM knowledge_card_type WHERE domain_id = 'english' ORDER BY id LIMIT 1",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        let card = create_item(
            &mut c,
            &serde_json::from_value(json!({"title": "to be on the fence", "domainId": "english", "cardTypeId": phrase, "shortDefinition": "no decidirse"})).unwrap(),
        )
        .unwrap();
        let reg = load_valid_registry(&c).unwrap();
        let method = reg
            .methods
            .iter()
            .find(|m| m.key == "en_productive_vocab")
            .unwrap();
        let rubric: serde_json::Map<_, _> = reg
            .assessments
            .iter()
            .find(|a| a.key == method.assessment_key)
            .unwrap()
            .criteria
            .iter()
            .map(|k| (k.key.clone(), json!(true)))
            .collect();
        let mut attempt = json!({
            "domainId": "english", "methodKey": method.key, "itemIds": [card.id], "seed": 1,
            "answer": {"fields": {"sentence_1": "I am on the fence.", "sentence_2": "She is on the fence."}, "rubric": rubric},
        });
        let first =
            submit_attempt(&mut c, &serde_json::from_value(attempt.clone()).unwrap()).unwrap();
        assert_eq!(of(&c, "english").used, 1);
        attempt["repeatsAttemptId"] = json!(first.attempt.id);
        for v in attempt["answer"]["rubric"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .take(1)
        {
            *v = json!(false);
        }
        submit_attempt(&mut c, &serde_json::from_value(attempt).unwrap()).unwrap();
        assert_eq!(of(&c, "english").used, 1);
    }
}
