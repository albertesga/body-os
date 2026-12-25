//! Ingestion of what an adapter collected: every item becomes a capture in the inbox (where the
//! existing duplicate detection flags repeats) and nothing already stored is ever modified.
use rusqlite::Connection;

use super::capture::{create_capture, Capture};
use crate::domain::capture::CaptureInput;
use crate::error::AppResult;

pub fn ingest(conn: &mut Connection, captures: &[CaptureInput]) -> AppResult<Vec<Capture>> {
    captures.iter().map(|c| create_capture(conn, c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, capture::get_detail};
    use crate::domain::integration::{
        Adapter, AdapterError, AdapterKind, AdapterManifest, AdapterRegistry, CaptureItem,
        ContentPolicy, Credentials, DataScope, OfficialSource,
    };

    struct Notes(AdapterManifest, Vec<CaptureItem>);
    impl Adapter for Notes {
        fn manifest(&self) -> &AdapterManifest {
            &self.0
        }
        fn collect(&self) -> Result<Vec<CaptureItem>, AdapterError> {
            Ok(self.1.clone())
        }
    }

    fn registry(items: Vec<CaptureItem>) -> AdapterRegistry {
        let mut reg = AdapterRegistry::default();
        reg.register(Box::new(Notes(
            AdapterManifest {
                id: "ebook-notes".into(),
                kind: AdapterKind::EbookNotes,
                version: "0.1.0".into(),
                description: "Notas exportadas por el usuario".into(),
                official_source: OfficialSource::UserExport,
                network: false,
                credentials: Credentials::None,
                reads: vec![],
                writes: vec![DataScope::CaptureInbox],
                content_policy: ContentPolicy::UserOwnedContent,
            },
            items,
        )))
        .unwrap();
        reg.set_enabled("ebook-notes", true);
        reg
    }

    #[test]
    fn collected_items_land_in_the_inbox_and_repeats_are_flagged_without_touching_cards() {
        let mut conn = db::open_in_memory().unwrap();
        let item = CaptureItem {
            title: "Subrayado".into(),
            url: String::new(),
            text: "Una idea del libro".into(),
            timestamp_seconds: None,
        };
        let reg = registry(vec![item.clone(), item]);
        let (ok, rejected) = reg.collect("ebook-notes").unwrap();
        assert!(rejected.is_empty());
        let cards_before: i64 = conn
            .query_row("SELECT COUNT(*) FROM knowledge_item", [], |r| r.get(0))
            .unwrap();
        let created = ingest(&mut conn, &ok).unwrap();
        assert_eq!(created.len(), 2);
        assert_eq!(created[0].source_note, "Adaptador: ebook-notes");
        let detail = get_detail(&conn, created[1].id).unwrap();
        assert_eq!(detail.duplicate_ids, vec![created[0].id]);
        let cards_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM knowledge_item", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cards_before, cards_after);
    }

    #[test]
    fn the_app_ships_without_registered_integrations() {
        assert!(AdapterRegistry::default().manifests().is_empty());
    }
}
