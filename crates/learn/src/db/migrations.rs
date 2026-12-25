use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

/// Ordered list of schema migrations. Never edit a published migration: append a new one.
const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/0001_app_meta.sql"),
    include_str!("../../migrations/0002_learning_profile.sql"),
    include_str!("../../migrations/0003_seed_learning_catalog.sql"),
    include_str!("../../migrations/0004_knowledge_cards.sql"),
    include_str!("../../migrations/0005_seed_card_types.sql"),
    include_str!("../../migrations/0006_knowledge_organization_search.sql"),
    include_str!("../../migrations/0007_knowledge_import.sql"),
    include_str!("../../migrations/0008_methodology_registry.sql"),
    include_str!("../../migrations/0009_seed_methodology_registry.sql"),
    include_str!("../../migrations/0010_practice_attempts.sql"),
    include_str!("../../migrations/0011_learning_sources.sql"),
    include_str!("../../migrations/0012_capture_inbox.sql"),
    include_str!("../../migrations/0013_extraction_candidates.sql"),
    include_str!("../../migrations/0014_focus_stage_registry.sql"),
    include_str!("../../migrations/0015_focus_sessions.sql"),
    include_str!("../../migrations/0016_video_sources.sql"),
    include_str!("../../migrations/0017_transcript_segments.sql"),
    include_str!("../../migrations/0018_video_activity_catalog.sql"),
    include_str!("../../migrations/0019_video_sessions.sql"),
    include_str!("../../migrations/0020_video_consolidation.sql"),
    include_str!("../../migrations/0021_retrieval_prompts.sql"),
    include_str!("../../migrations/0022_review_engine.sql"),
    include_str!("../../migrations/0023_skill_practice_scheduler.sql"),
    include_str!("../../migrations/0024_study_goals.sql"),
    include_str!("../../migrations/0025_knowledge_graph.sql"),
    include_str!("../../migrations/0026_learning_calendar.sql"),
    include_str!("../../migrations/0027_recommendation_feedback.sql"),
    include_str!("../../migrations/0028_analytics_references.sql"),
    include_str!("../../migrations/0029_learning_reports.sql"),
    include_str!("../../migrations/0030_data_events.sql"),
    include_str!("../../migrations/0031_starter_pack.sql"),
];

pub fn migrations() -> Migrations<'static> {
    Migrations::new(MIGRATIONS.iter().map(|sql| M::up(sql)).collect())
}

/// A new database with the schema of an earlier version, or the latest one it knows.
pub(crate) fn to_version(conn: &mut Connection, version: i64) -> rusqlite_migration::Result<()> {
    let version = usize::try_from(version).unwrap_or(0).min(latest_version());
    migrations().to_version(conn, version)
}

pub fn sources() -> &'static [&'static str] {
    MIGRATIONS
}

/// Number of migrations known to this build (the latest schema version).
pub const fn latest_version() -> usize {
    MIGRATIONS.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        assert!(migrations().validate().is_ok());
    }
}
