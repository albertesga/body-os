//! Contracts for future integrations (browser capture, YouTube references, reading apps, e-book
//! notes, calendar, mobile devices, audio sources). Only interfaces live here: no connector ships
//! with the app and every adapter would be off until the user enables it.
//!
//! Hard rules enforced when an adapter is registered: official sources only (documented API, the
//! user's own export or a local file), no scraping, no plain-text credentials, no downloading of
//! copyrighted material (web and video items are references only), and everything an adapter
//! brings in lands in the capture inbox for the user to decide, never over existing knowledge.
use serde::{Deserialize, Serialize};

use crate::domain::capture::{validate_capture, CaptureInput, CaptureKind};
use crate::error::Issue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterKind {
    BrowserCapture,
    YoutubeReference,
    ReadingApp,
    EbookNotes,
    Calendar,
    MobileDevice,
    AudioSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfficialSource {
    /// A documented API offered by the service itself.
    OfficialApi,
    /// An export the user made from the service (Markdown, HTML, JSON, ICS…).
    UserExport,
    LocalFile,
    /// Never accepted: declared so that a manifest can be rejected explicitly.
    UnofficialScraping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Credentials {
    None,
    /// Stored only in the operating system keychain and excluded from exports and backups.
    OsKeychain,
    /// Never accepted.
    PlainText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentPolicy {
    /// Only URL, title and timestamps; the content itself is never copied.
    ReferenceOnly,
    /// Text the user wrote or owns (their notes, highlights, exports).
    UserOwnedContent,
    /// Never accepted.
    CopyrightedDownload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataScope {
    CaptureInbox,
    KnowledgeCards,
    Reviews,
    Calendar,
    AudioFiles,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterManifest {
    pub id: String,
    pub kind: AdapterKind,
    pub version: String,
    pub description: String,
    pub official_source: OfficialSource,
    /// Whether the adapter talks to the network when it runs.
    pub network: bool,
    pub credentials: Credentials,
    pub reads: Vec<DataScope>,
    pub writes: Vec<DataScope>,
    pub content_policy: ContentPolicy,
}

pub fn validate_manifest(m: &AdapterManifest) -> Result<(), Vec<Issue>> {
    let mut issues = Vec::new();
    let mut err = |p: &str, msg: &str| issues.push(Issue::new(p, msg));
    if m.id.is_empty()
        || !m
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        err(
            "id",
            "El identificador usa solo minúsculas, números y guiones",
        );
    }
    if m.official_source == OfficialSource::UnofficialScraping {
        err("officialSource", "Solo se admiten APIs oficiales, exportaciones del usuario o archivos locales; no scraping");
    }
    if m.credentials == Credentials::PlainText {
        err(
            "credentials",
            "Las credenciales solo pueden guardarse en el llavero del sistema",
        );
    }
    if m.network && m.official_source != OfficialSource::OfficialApi {
        err(
            "network",
            "Un adaptador con red debe usar una API oficial documentada",
        );
    }
    if m.credentials == Credentials::OsKeychain && !m.network {
        err(
            "credentials",
            "Un adaptador sin red no necesita credenciales",
        );
    }
    if m.content_policy == ContentPolicy::CopyrightedDownload {
        err(
            "contentPolicy",
            "No se descarga contenido con copyright: solo referencias o contenido del usuario",
        );
    }
    if matches!(
        m.kind,
        AdapterKind::YoutubeReference | AdapterKind::BrowserCapture
    ) && m.content_policy != ContentPolicy::ReferenceOnly
    {
        err(
            "contentPolicy",
            "Web y vídeo solo guardan la referencia (URL, título, marcas de tiempo)",
        );
    }
    if m.writes.iter().any(|w| *w != DataScope::CaptureInbox) {
        err(
            "writes",
            "Un adaptador solo puede escribir en la bandeja de captura",
        );
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// What an adapter hands over. It becomes a capture the user reviews; it never edits a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureItem {
    pub title: String,
    pub url: String,
    /// Text the user owns (notes, highlights). Must be empty for `ReferenceOnly` adapters.
    pub text: String,
    pub timestamp_seconds: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterError(pub String);

/// An integration. Implementations (none are included) only read from the official source.
pub trait Adapter: Send + Sync {
    fn manifest(&self) -> &AdapterManifest;
    fn collect(&self) -> Result<Vec<CaptureItem>, AdapterError>;
}

fn timestamp_text(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Converts an item into a capture for the inbox, enforcing the adapter's content policy.
pub fn to_capture(m: &AdapterManifest, item: &CaptureItem) -> Result<CaptureInput, Vec<Issue>> {
    if m.content_policy == ContentPolicy::ReferenceOnly && !item.text.trim().is_empty() {
        return Err(vec![Issue::new(
            "text",
            "Un adaptador de solo referencia no puede traer el contenido",
        )]);
    }
    let video = m.kind == AdapterKind::YoutubeReference;
    let input = CaptureInput {
        kind: if video {
            CaptureKind::VideoReference
        } else if item.url.trim().is_empty() {
            CaptureKind::Text
        } else {
            CaptureKind::Url
        },
        content: if item.text.trim().is_empty() {
            item.title.clone()
        } else {
            item.text.clone()
        },
        title: item.title.clone(),
        source_note: format!("Adaptador: {}", m.id),
        url: item.url.clone(),
        timestamp: item.timestamp_seconds.map(timestamp_text),
        ..Default::default()
    };
    validate_capture(&input)?;
    Ok(input)
}

/// Captures to create and the items rejected (with the reasons).
pub type Collected = (Vec<CaptureInput>, Vec<(CaptureItem, Vec<Issue>)>);

/// Registered adapters. Empty by default; each one is disabled until the user enables it.
#[derive(Default)]
pub struct AdapterRegistry {
    adapters: Vec<(Box<dyn Adapter>, bool)>,
}

impl AdapterRegistry {
    pub fn register(&mut self, adapter: Box<dyn Adapter>) -> Result<(), Vec<Issue>> {
        validate_manifest(adapter.manifest())?;
        if self
            .adapters
            .iter()
            .any(|(a, _)| a.manifest().id == adapter.manifest().id)
        {
            return Err(vec![Issue::new(
                "id",
                "Ya hay un adaptador con ese identificador",
            )]);
        }
        self.adapters.push((adapter, false));
        Ok(())
    }

    pub fn manifests(&self) -> Vec<(&AdapterManifest, bool)> {
        self.adapters
            .iter()
            .map(|(a, on)| (a.manifest(), *on))
            .collect()
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        match self
            .adapters
            .iter_mut()
            .find(|(a, _)| a.manifest().id == id)
        {
            Some((_, on)) => {
                *on = enabled;
                true
            }
            None => false,
        }
    }

    /// Runs an enabled adapter and returns the captures to create plus the items rejected.
    pub fn collect(&self, id: &str) -> Result<Collected, AdapterError> {
        let (adapter, enabled) = self
            .adapters
            .iter()
            .find(|(a, _)| a.manifest().id == id)
            .ok_or_else(|| AdapterError(format!("Adaptador {id} no registrado")))?;
        if !enabled {
            return Err(AdapterError(format!("El adaptador {id} no está activado")));
        }
        let (mut ok, mut rejected) = (Vec::new(), Vec::new());
        for item in adapter.collect()? {
            match to_capture(adapter.manifest(), &item) {
                Ok(c) => ok.push(c),
                Err(issues) => rejected.push((item, issues)),
            }
        }
        Ok((ok, rejected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(kind: AdapterKind) -> AdapterManifest {
        AdapterManifest {
            id: "fixture".into(),
            kind,
            version: "0.1.0".into(),
            description: "Fixture".into(),
            official_source: OfficialSource::UserExport,
            network: false,
            credentials: Credentials::None,
            reads: vec![],
            writes: vec![DataScope::CaptureInbox],
            content_policy: ContentPolicy::UserOwnedContent,
        }
    }

    struct Fixture(AdapterManifest, Vec<CaptureItem>);
    impl Adapter for Fixture {
        fn manifest(&self) -> &AdapterManifest {
            &self.0
        }
        fn collect(&self) -> Result<Vec<CaptureItem>, AdapterError> {
            Ok(self.1.clone())
        }
    }

    fn item(title: &str, text: &str) -> CaptureItem {
        CaptureItem {
            title: title.into(),
            url: String::new(),
            text: text.into(),
            timestamp_seconds: None,
        }
    }

    fn paths(r: Result<(), Vec<Issue>>) -> Vec<String> {
        r.unwrap_err().into_iter().map(|i| i.path).collect()
    }

    #[test]
    fn a_plain_user_export_manifest_is_valid() {
        assert!(validate_manifest(&manifest(AdapterKind::EbookNotes)).is_ok());
    }

    #[test]
    fn scraping_plaintext_credentials_and_copyrighted_downloads_are_rejected() {
        let mut m = manifest(AdapterKind::ReadingApp);
        m.official_source = OfficialSource::UnofficialScraping;
        assert_eq!(paths(validate_manifest(&m)), ["officialSource"]);
        let mut m = manifest(AdapterKind::ReadingApp);
        m.credentials = Credentials::PlainText;
        assert!(paths(validate_manifest(&m)).contains(&"credentials".to_string()));
        let mut m = manifest(AdapterKind::ReadingApp);
        m.content_policy = ContentPolicy::CopyrightedDownload;
        assert!(paths(validate_manifest(&m)).contains(&"contentPolicy".to_string()));
    }

    #[test]
    fn network_requires_an_official_api_and_keychain_requires_network() {
        let mut m = manifest(AdapterKind::Calendar);
        m.network = true;
        assert_eq!(paths(validate_manifest(&m)), ["network"]);
        m.official_source = OfficialSource::OfficialApi;
        m.credentials = Credentials::OsKeychain;
        assert!(validate_manifest(&m).is_ok());
        let mut local = manifest(AdapterKind::Calendar);
        local.credentials = Credentials::OsKeychain;
        assert_eq!(paths(validate_manifest(&local)), ["credentials"]);
    }

    #[test]
    fn web_and_video_adapters_are_reference_only() {
        for kind in [AdapterKind::YoutubeReference, AdapterKind::BrowserCapture] {
            assert_eq!(paths(validate_manifest(&manifest(kind))), ["contentPolicy"]);
        }
    }

    #[test]
    fn adapters_can_only_write_to_the_capture_inbox() {
        let mut m = manifest(AdapterKind::EbookNotes);
        m.writes = vec![DataScope::CaptureInbox, DataScope::KnowledgeCards];
        assert_eq!(paths(validate_manifest(&m)), ["writes"]);
    }

    #[test]
    fn registry_is_empty_by_default_and_adapters_start_disabled() {
        let mut reg = AdapterRegistry::default();
        assert!(reg.manifests().is_empty());
        reg.register(Box::new(Fixture(
            manifest(AdapterKind::EbookNotes),
            vec![item("Nota", "Mi subrayado")],
        )))
        .unwrap();
        assert!(!reg.manifests()[0].1);
        assert!(reg
            .collect("fixture")
            .unwrap_err()
            .0
            .contains("no está activado"));
        assert!(reg.set_enabled("fixture", true));
        let (ok, rejected) = reg.collect("fixture").unwrap();
        assert_eq!((ok.len(), rejected.len()), (1, 0));
        assert_eq!(ok[0].source_note, "Adaptador: fixture");
    }

    #[test]
    fn registry_rejects_invalid_and_duplicate_manifests() {
        let mut reg = AdapterRegistry::default();
        let mut bad = manifest(AdapterKind::EbookNotes);
        bad.official_source = OfficialSource::UnofficialScraping;
        assert!(reg.register(Box::new(Fixture(bad, vec![]))).is_err());
        reg.register(Box::new(Fixture(manifest(AdapterKind::EbookNotes), vec![])))
            .unwrap();
        assert!(reg
            .register(Box::new(Fixture(manifest(AdapterKind::EbookNotes), vec![])))
            .is_err());
        assert!(reg.collect("missing").is_err());
    }

    #[test]
    fn reference_only_items_cannot_carry_content_and_become_video_references() {
        let mut m = manifest(AdapterKind::YoutubeReference);
        m.content_policy = ContentPolicy::ReferenceOnly;
        assert!(validate_manifest(&m).is_ok());
        let ok = CaptureItem {
            title: "Charla".into(),
            url: "https://www.youtube.com/watch?v=abc".into(),
            text: String::new(),
            timestamp_seconds: Some(3725),
        };
        let c = to_capture(&m, &ok).unwrap();
        assert_eq!(c.kind, CaptureKind::VideoReference);
        assert_eq!(c.timestamp.as_deref(), Some("1:02:05"));
        let copied = CaptureItem {
            text: "transcripción copiada".into(),
            ..ok
        };
        assert!(to_capture(&m, &copied).is_err());
    }

    #[test]
    fn non_web_urls_are_rejected_by_the_capture_rules() {
        let m = manifest(AdapterKind::ReadingApp);
        let bad = CaptureItem {
            title: "x".into(),
            url: "file:///etc/passwd".into(),
            text: "t".into(),
            timestamp_seconds: None,
        };
        assert!(to_capture(&m, &bad).is_err());
    }
}
