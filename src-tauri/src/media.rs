//! Answers of the read-only `bodyos-media` protocol: byte ranges (WebKit needs them to play a
//! video) and the exercise clips and recipe videos, which are embedded in the binary.

use body_os_domain::goals::media::{parse_range, ByteRange};

/// Name of the protocol.
pub const MEDIA_SCHEME: &str = "bodyos-media";

/// Largest body of one partial (206) response; players ask for the rest.
pub const MAX_CHUNK: u64 = 4 * 1024 * 1024;

/// Unguessable part of an address, new in every run. The tutorial player shares the WebView
/// with the app, so a script of YouTube could ask for `bodyos-media://localhost/1`, `/2`…
/// and learn how many photos there are; it cannot guess this. `None` (no randomness) closes
/// the door instead of opening it.
pub fn random_token() -> Option<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

#[derive(Debug)]
pub struct MediaResponse {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl MediaResponse {
    pub fn status(status: u16) -> Self {
        Self {
            status,
            headers: vec![("Cache-Control", "no-store".into())],
            body: vec![],
        }
    }
}

/// Serves `len` bytes honouring `range`; `read(start, count)` returns the requested part.
pub fn ranged(
    mime: &str,
    len: u64,
    range: Option<&str>,
    read: impl FnOnce(u64, usize) -> Option<Vec<u8>>,
) -> MediaResponse {
    let mut headers = vec![
        ("Content-Type", mime.to_string()),
        ("Accept-Ranges", "bytes".to_string()),
        ("Cache-Control", "no-store".to_string()),
        ("X-Content-Type-Options", "nosniff".to_string()),
    ];
    let (status, start, end) = match parse_range(range, len) {
        // Never load more than one chunk: a large file without a usable range is answered
        // with its first chunk as 206, so memory stays bounded.
        ByteRange::Full if len > MAX_CHUNK => (206, 0, MAX_CHUNK - 1),
        ByteRange::Full => (200, 0, len.saturating_sub(1)),
        ByteRange::Partial { start, end } => (206, start, end.min(start + MAX_CHUNK - 1)),
        ByteRange::Unsatisfiable => {
            let mut r = MediaResponse::status(416);
            r.headers.push(("Content-Range", format!("bytes */{len}")));
            return r;
        }
    };
    let count = if len == 0 { 0 } else { end - start + 1 };
    let Some(body) = read(start, count as usize) else {
        return MediaResponse::status(404);
    };
    if status == 206 {
        headers.push(("Content-Range", format!("bytes {start}-{end}/{len}")));
    }
    headers.push(("Content-Length", count.to_string()));
    MediaResponse {
        status,
        headers,
        body,
    }
}

macro_rules! clips {
    ($($id:literal),* $(,)?) => {
        &[$((
            concat!("/clip/", $id, "/clip.mp4"),
            include_bytes!(concat!("../../data/exercises/media/", $id, "/clip.mp4")),
        )),*]
    };
}

/// Path in the protocol and content of every clip of the catalog.
const CLIPS: &[(&str, &[u8])] = clips![
    "barbell-back-squat",
    "barbell-bench-press",
    "barbell-incline-bench-press",
    "barbell-overhead-press",
    "conventional-deadlift",
    "barbell-bent-over-row",
    "pull-up",
    "hanging-knee-raise",
    "jump-squat",
    "snap-down",
    "drop-landing",
    "pogo-jump",
    "countermovement-jump",
    "box-jump",
    "seated-box-jump",
    "broad-jump",
    "tuck-jump",
    "hurdle-hop",
    "drop-jump",
    "split-squat-jump",
    "single-leg-pogo",
    "single-leg-hop",
    "lateral-bound",
    "skater-jump",
    "lateral-line-hop",
    "alternate-leg-bound",
    "power-skip",
    "jump-rope",
    "jumping-jack",
    "high-knees",
    "fast-feet",
    "lateral-shuffle",
    "split-step",
    "plyometric-push-up",
    "medicine-ball-chest-pass",
    "medicine-ball-rotational-throw",
    "medicine-ball-slam",
    "medicine-ball-overhead-throw",
];

/// `/clip/<exercise id>/clip.mp4`, or `None` when it is not one of the embedded clips.
pub fn serve_clip(path: &str, range: Option<&str>) -> Option<MediaResponse> {
    let (_, bytes) = CLIPS.iter().find(|(p, _)| *p == path)?;
    Some(embedded(bytes, range))
}

/// `/recipe/<video>.mp4`, or `None` when it is not one of the recipes' videos.
pub fn serve_recipe_video(path: &str, range: Option<&str>) -> Option<MediaResponse> {
    let bytes = body_os_food::videos::find(path.strip_prefix("/recipe/")?)?;
    Some(embedded(bytes, range))
}

fn embedded(bytes: &[u8], range: Option<&str>) -> MediaResponse {
    ranged("video/mp4", bytes.len() as u64, range, |start, n| {
        let start = start as usize;
        bytes.get(start..start + n).map(<[u8]>::to_vec)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use body_os_domain::exercise::ExerciseCatalog;
    use std::collections::BTreeSet;

    #[test]
    fn embedded_clips_are_the_ones_of_the_catalog() {
        let catalog: BTreeSet<String> = ExerciseCatalog::bundled()
            .exercises
            .iter()
            .filter_map(|e| e.clip.as_ref())
            .map(|c| format!("/clip/{}", c.file))
            .collect();
        let embedded: BTreeSet<String> = CLIPS.iter().map(|(p, _)| p.to_string()).collect();
        assert_eq!(embedded, catalog);
    }

    #[test]
    fn clips_are_served_whole_and_by_ranges() {
        let path = "/clip/pull-up/clip.mp4";
        let all = serve_clip(path, None).unwrap();
        assert_eq!(all.status, 200);
        assert_eq!(&all.body[4..8], b"ftyp");
        // WebKit asks for the first two bytes to learn whether ranges work.
        let two = serve_clip(path, Some("bytes=0-1")).unwrap();
        assert_eq!((two.status, two.body.len()), (206, 2));
        assert!(two
            .headers
            .contains(&("Content-Range", format!("bytes 0-1/{}", all.body.len()))));
        let past = format!("bytes={}-", all.body.len());
        assert_eq!(serve_clip(path, Some(&past)).unwrap().status, 416);
    }

    #[test]
    fn recipe_videos_are_served_by_ranges() {
        let path = "/recipe/miso-soup.mp4";
        let all = serve_recipe_video(path, None).unwrap();
        assert_eq!(&all.body[4..8], b"ftyp");
        let two = serve_recipe_video(path, Some("bytes=0-1")).unwrap();
        assert_eq!((two.status, two.body.len()), (206, 2));
        for p in [
            "/recipe/",
            "/recipe/other.mp4",
            "/recipe/../clip/pull-up/clip.mp4",
            "/miso-soup.mp4",
        ] {
            assert!(serve_recipe_video(p, None).is_none(), "{p}");
        }
    }

    #[test]
    fn other_paths_are_not_clips() {
        for p in [
            "/clip/",
            "/clip/heel-walk/clip.mp4",
            "/clip/../secret",
            "/clip/pull-up/clip.mp4/",
            "/1",
        ] {
            assert!(serve_clip(p, None).is_none(), "{p}");
        }
    }
}
