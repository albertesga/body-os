//! Photo and video rules, independent of Tauri: the type is decided by the file's
//! signature (never by its name or by the WebView), sizes are capped, stored names are
//! generated, and the `bodyos-media` protocol only accepts `/<numeric id>` and simple
//! byte ranges.

use super::MediaKind;
use crate::ValidationError;

/// Product limits, not evidence.
pub const MAX_PHOTO_BYTES: u64 = 25 * 1024 * 1024;
pub const MAX_VIDEO_BYTES: u64 = 500 * 1024 * 1024;
pub const MAX_MEDIA_PER_ATTEMPT: usize = 5;
/// Bytes read from the start of a file to identify it.
pub const SNIFF_BYTES: usize = 16;
/// Extensions offered by the native dialog (a hint only; content decides).
pub const DIALOG_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "heic", "mp4", "m4v", "mov"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Jpeg,
    Png,
    Heic,
    Mp4,
    Mov,
}

impl MediaType {
    pub const ALL: [MediaType; 5] = [
        MediaType::Jpeg,
        MediaType::Png,
        MediaType::Heic,
        MediaType::Mp4,
        MediaType::Mov,
    ];

    pub fn mime(self) -> &'static str {
        match self {
            MediaType::Jpeg => "image/jpeg",
            MediaType::Png => "image/png",
            MediaType::Heic => "image/heic",
            MediaType::Mp4 => "video/mp4",
            MediaType::Mov => "video/quicktime",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            MediaType::Jpeg => "jpg",
            MediaType::Png => "png",
            MediaType::Heic => "heic",
            MediaType::Mp4 => "mp4",
            MediaType::Mov => "mov",
        }
    }

    pub fn kind(self) -> MediaKind {
        match self {
            MediaType::Jpeg | MediaType::Png | MediaType::Heic => MediaKind::Photo,
            MediaType::Mp4 | MediaType::Mov => MediaKind::Video,
        }
    }

    pub fn from_mime(mime: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.mime() == mime)
    }

    pub fn max_bytes(self) -> u64 {
        match self.kind() {
            MediaKind::Photo => MAX_PHOTO_BYTES,
            MediaKind::Video => MAX_VIDEO_BYTES,
        }
    }
}

/// Identifies a file by its first bytes. ISO-BMFF files (HEIC, MP4, MOV) carry `ftyp`
/// at offset 4 followed by the major brand.
pub fn sniff(head: &[u8]) -> Option<MediaType> {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(MediaType::Jpeg);
    }
    if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(MediaType::Png);
    }
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        return match &head[8..12] {
            b"heic" | b"heix" | b"heim" | b"heis" | b"mif1" | b"msf1" => Some(MediaType::Heic),
            b"qt  " => Some(MediaType::Mov),
            b"isom" | b"iso2" | b"iso4" | b"iso5" | b"iso6" | b"mp41" | b"mp42" | b"avc1"
            | b"M4V " | b"M4VH" | b"dash" => Some(MediaType::Mp4),
            _ => None,
        };
    }
    None
}

/// Size check with the limit in the message.
pub fn check_size(t: MediaType, size: u64) -> Result<(), ValidationError> {
    if size == 0 {
        return Err(ValidationError::new("media", "El archivo está vacío."));
    }
    if size > t.max_bytes() {
        let msg = match t.kind() {
            MediaKind::Photo => "La foto supera el límite de 25 MB.",
            MediaKind::Video => "El vídeo supera el límite de 500 MB.",
        };
        return Err(ValidationError::new("media", msg));
    }
    Ok(())
}

pub fn unsupported() -> ValidationError {
    ValidationError::new(
        "media",
        "Formato no admitido. Usa una foto JPEG, PNG o HEIC o un vídeo MP4 o MOV.",
    )
}

/// Stored file name: 32 lowercase hex characters from 16 random bytes and the
/// extension of the detected type. The original name is never kept.
pub fn stored_name(random: [u8; 16], t: MediaType) -> String {
    let hex: String = random.iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex}.{}", t.extension())
}

/// Accepts only names produced by [`stored_name`]: no separators, no dots but the
/// extension's, so a stored name can never leave the media folder.
pub fn is_stored_name(name: &str) -> bool {
    let Some((stem, ext)) = name.split_once('.') else {
        return false;
    };
    stem.len() == 32
        && stem
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && MediaType::ALL.iter().any(|t| t.extension() == ext)
}

/// Path of a `bodyos-media` request: exactly `/<id>` with 1–10 ASCII digits and no
/// leading zero. Anything else (paths, `..`, queries, text) is rejected.
pub fn parse_media_path(path: &str) -> Option<u32> {
    let digits = path.strip_prefix('/')?;
    if digits.is_empty()
        || digits.len() > 10
        || digits.starts_with('0')
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    digits.parse().ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    /// No (or ignorable) Range header: whole file, status 200.
    Full,
    /// Inclusive `start..=end`, status 206.
    Partial { start: u64, end: u64 },
    /// Status 416.
    Unsatisfiable,
}

/// Parses a single `bytes=` range (`a-b`, `a-`, `-n`). Multiple ranges or other units
/// fall back to `Full`; the server still caps the body at one chunk.
pub fn parse_range(header: Option<&str>, len: u64) -> ByteRange {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return ByteRange::Full;
    };
    if spec.contains(',') {
        return ByteRange::Full;
    }
    let Some((a, b)) = spec.trim().split_once('-') else {
        return ByteRange::Unsatisfiable;
    };
    let num = |s: &str| -> Option<u64> {
        let s = s.trim();
        (!s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    };
    if len == 0 {
        return ByteRange::Unsatisfiable;
    }
    let last = len - 1;
    match (a.trim().is_empty(), num(a), num(b)) {
        // Suffix: the last n bytes.
        (true, _, Some(n)) if n > 0 => ByteRange::Partial {
            start: len.saturating_sub(n),
            end: last,
        },
        (false, Some(start), None) if b.trim().is_empty() && start <= last => {
            ByteRange::Partial { start, end: last }
        }
        (false, Some(start), Some(end)) if start <= end && start <= last => ByteRange::Partial {
            start,
            end: end.min(last),
        },
        _ => ByteRange::Unsatisfiable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ftyp(brand: &[u8; 4]) -> Vec<u8> {
        let mut v = vec![0, 0, 0, 0x18];
        v.extend_from_slice(b"ftyp");
        v.extend_from_slice(brand);
        v.extend_from_slice(&[0, 0, 0, 0]);
        v
    }

    #[test]
    fn type_comes_from_the_content() {
        assert_eq!(
            sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            Some(MediaType::Jpeg)
        );
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0]),
            Some(MediaType::Png)
        );
        assert_eq!(sniff(&ftyp(b"qt  ")), Some(MediaType::Mov));
        assert_eq!(sniff(&ftyp(b"isom")), Some(MediaType::Mp4));
        assert_eq!(sniff(&ftyp(b"heic")), Some(MediaType::Heic));
        // An executable named foto.jpg is rejected: the name is never looked at.
        assert_eq!(sniff(b"\x7fELF\x02\x01\x01\0\0\0\0\0"), None);
        assert_eq!(sniff(b"MZ\x90\0\x03\0\0\0\x04\0\0\0"), None);
        assert_eq!(sniff(&ftyp(b"abcd")), None);
        assert_eq!(sniff(b""), None);
        assert_eq!(MediaType::Mov.mime(), "video/quicktime");
        assert_eq!(MediaType::from_mime("video/mp4"), Some(MediaType::Mp4));
    }

    #[test]
    fn size_limits() {
        assert!(check_size(MediaType::Mov, 80 * 1024 * 1024).is_ok());
        let e = check_size(MediaType::Mp4, 700 * 1024 * 1024).unwrap_err();
        assert!(e.message.contains("500 MB"));
        assert!(check_size(MediaType::Jpeg, 26 * 1024 * 1024)
            .unwrap_err()
            .message
            .contains("25 MB"));
        assert!(check_size(MediaType::Png, 0).is_err());
    }

    #[test]
    fn stored_names_are_generated_and_safe() {
        let n = stored_name([0xab; 16], MediaType::Jpeg);
        assert_eq!(n, format!("{}.jpg", "ab".repeat(16)));
        assert!(is_stored_name(&n));
        assert!(!is_stored_name("Mi handstand Barcelona.jpg"));
        assert!(!is_stored_name(&format!("../{}", n)));
        assert!(!is_stored_name(&format!("{}.exe", "ab".repeat(16))));
        assert!(!is_stored_name(&format!("{}.jpg", "AB".repeat(16))));
        assert!(!is_stored_name(&format!("{}.jpg.png", "ab".repeat(16))));
    }

    #[test]
    fn protocol_paths_are_only_ids() {
        assert_eq!(parse_media_path("/12"), Some(12));
        for bad in [
            "/../../etc/passwd",
            "/",
            "",
            "12",
            "/012",
            "/12/",
            "/12?x=1",
            "/1a",
            "/99999999999",
            "/%2e%2e",
        ] {
            assert_eq!(parse_media_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn byte_ranges() {
        assert_eq!(parse_range(None, 100), ByteRange::Full);
        assert_eq!(
            parse_range(Some("bytes=0-1023"), 5000),
            ByteRange::Partial {
                start: 0,
                end: 1023
            }
        );
        assert_eq!(
            parse_range(Some("bytes=100-"), 5000),
            ByteRange::Partial {
                start: 100,
                end: 4999
            }
        );
        assert_eq!(
            parse_range(Some("bytes=-500"), 5000),
            ByteRange::Partial {
                start: 4500,
                end: 4999
            }
        );
        assert_eq!(
            parse_range(Some("bytes=0-99999"), 5000),
            ByteRange::Partial {
                start: 0,
                end: 4999
            }
        );
        assert_eq!(
            parse_range(Some("bytes=6000-"), 5000),
            ByteRange::Unsatisfiable
        );
        assert_eq!(
            parse_range(Some("bytes=9-3"), 5000),
            ByteRange::Unsatisfiable
        );
        assert_eq!(
            parse_range(Some("bytes=abc"), 5000),
            ByteRange::Unsatisfiable
        );
        assert_eq!(parse_range(Some("bytes=0-1,5-9"), 5000), ByteRange::Full);
        assert_eq!(parse_range(Some("items=0-1"), 5000), ByteRange::Full);
    }
}
