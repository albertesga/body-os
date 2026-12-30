//! YouTube tutorials and documentaries. YouTube refuses to play inside pages served from `tauri://localhost`
//! (error 153, tauri-apps/tauri#14422), so the player lives in a tiny page that this module
//! serves over `http://localhost:<port>`. That page is the only thing the server knows: it
//! reads no files, answers only for the video ids of the bundled catalogs (the tutorials of the
//! exercises and the documentaries of Aprender) and for the ones of the user's own sources that
//! they asked to watch since the app started, and has no access to
//! commands (its origin is remote for Tauri and no capability names it).
//!
//! It binds to the loopback interface on a free port the first time a tutorial is played, and
//! stops answering while internet videos are off. The path carries a random token, so a web
//! page open in the browser cannot find out that Body OS is running by trying ports.
//! The WebView never sends a URL. The video id it sends for an exercise is only accepted if it is
//! one of that exercise in the bundled catalog; the others are looked up here from the key of the
//! documentary or the id of the source.

use std::collections::HashSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use body_os_domain::exercise::{is_youtube_id, ExerciseCatalog, ExerciseLookup, Tutorial};
use body_os_domain::preferences::AppPreferences;
use body_os_domain::ValidationError;
use tauri::State;

use crate::commands::{now_utc, AppState};
use crate::error::AppError;
use crate::learn::is_documentary_video;
use crate::media::random_token;

/// Longest start of a video, in seconds: six figures, as the marks of a source.
const MAX_START_DIGITS: usize = 6;
const MAX_REQUEST: usize = 8 * 1024;
const MAX_CONNECTIONS: usize = 8;
const REQUEST_TIME: Duration = Duration::from_secs(5);
const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// The local page server: not started until needed, and shut while videos are off.
#[derive(Default)]
pub struct Bridge {
    address: Mutex<Option<Address>>,
    enabled: Arc<AtomicBool>,
    own: OwnVideos,
}

/// Videos of the user's own sources that they asked to watch. Forgotten when the app closes.
#[derive(Clone, Default)]
struct OwnVideos(Arc<Mutex<HashSet<String>>>);

impl OwnVideos {
    fn allow(&self, id: &str) {
        let mut ids = self.0.lock().unwrap_or_else(|e| e.into_inner());
        ids.insert(id.to_string());
    }

    fn has(&self, id: &str) -> bool {
        let ids = self.0.lock().unwrap_or_else(|e| e.into_inner());
        ids.contains(id)
    }
}

/// Where the server answers: `http://localhost:<port>/v/<token>/<video id>`.
#[derive(Clone, Debug, PartialEq)]
struct Address {
    port: u16,
    token: String,
}

impl Bridge {
    /// Address of the server, starting it the first time.
    fn address(&self) -> Result<Address, AppError> {
        let mut address = self.address.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(a) = &*address {
            return Ok(a.clone());
        }
        let failed = |e: std::io::Error| {
            eprintln!("[body-os] cannot start the tutorial page: {e}");
            AppError::unavailable("No se ha podido preparar el reproductor.")
        };
        let token = random_token().ok_or_else(AppError::internal)?;
        let (port, listeners) = bind().map_err(failed)?;
        let a = Address { port, token };
        let open = Arc::new(AtomicUsize::new(0));
        for listener in listeners {
            let (a, open, enabled) = (a.clone(), open.clone(), self.enabled.clone());
            let own = self.own.clone();
            std::thread::Builder::new()
                .name("tutorial-bridge".into())
                .spawn(move || accept(&listener, &a, &open, &enabled, &own))
                .map_err(failed)?;
        }
        *address = Some(a.clone());
        Ok(a)
    }
}

/// A free port taken on both loopback addresses: `localhost` can mean `::1` too, and another
/// program listening there would answer in our place. Without IPv6, only IPv4.
fn bind() -> std::io::Result<(u16, Vec<TcpListener>)> {
    const TRIES: usize = 5;
    for _ in 0..TRIES {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = v4.local_addr()?.port();
        match TcpListener::bind((Ipv6Addr::LOCALHOST, port)) {
            Ok(v6) => return Ok((port, vec![v4, v6])),
            Err(e) if e.kind() == ErrorKind::AddrInUse => {}
            Err(_) => return Ok((port, vec![v4])),
        }
    }
    Err(ErrorKind::AddrInUse.into())
}

/// Counts an open connection until it is dropped, even if its thread panics.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Option<Self> {
        let slot = Self(open.clone());
        (open.fetch_add(1, Ordering::SeqCst) < MAX_CONNECTIONS).then_some(slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn accept(
    listener: &TcpListener,
    address: &Address,
    open: &Arc<AtomicUsize>,
    enabled: &Arc<AtomicBool>,
    own: &OwnVideos,
) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            // For example, out of file descriptors: do not spin.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let Some(slot) = Slot::take(open) else {
            continue;
        };
        let (address, enabled, own) = (address.clone(), enabled.clone(), own.clone());
        // If the thread cannot start, the closure is dropped and the slot with it.
        let _ = std::thread::Builder::new().spawn(move || {
            serve(&mut stream, &address, &enabled, &own);
            drop(slot);
        });
    }
}

fn serve(stream: &mut TcpStream, address: &Address, enabled: &AtomicBool, own: &OwnVideos) {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let Some(head) = read_head(stream) else {
        return;
    };
    let answer = if enabled.load(Ordering::SeqCst) {
        respond(&head, address, ExerciseCatalog::bundled(), own)
    } else {
        Answer::empty(404, "Not Found")
    };
    let _ = stream.write_all(answer.to_http().as_bytes());
}

/// Reads up to the blank line that ends the headers, within a size and a time limit.
fn read_head(stream: &mut impl Read) -> Option<String> {
    let started = Instant::now();
    let mut head = Vec::new();
    let mut buf = [0u8; 1024];
    while started.elapsed() < REQUEST_TIME {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        head.extend_from_slice(&buf[..n]);
        if let Some(end) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            head.truncate(end);
            return String::from_utf8(head).ok();
        }
        if head.len() > MAX_REQUEST {
            return None;
        }
    }
    None
}

#[derive(Debug, PartialEq)]
struct Answer {
    status: u16,
    reason: &'static str,
    body: String,
}

impl Answer {
    fn empty(status: u16, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            body: String::new(),
        }
    }

    fn to_http(&self) -> String {
        // No `frame-ancestors`: the page has nothing to protect (no data, no actions), and the
        // app's own scheme cannot be named there reliably in every WebView.
        format!(
            "HTTP/1.1 {} {}\r\n\
             Content-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\n\
             Content-Security-Policy: default-src 'none'; frame-src https://www.youtube-nocookie.com; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\r\n\
             Referrer-Policy: strict-origin-when-cross-origin\r\n\
             X-Content-Type-Options: nosniff\r\n\
             Cache-Control: no-store\r\n\
             Connection: close\r\n\r\n{}",
            self.status,
            self.reason,
            self.body.len(),
            self.body
        )
    }
}

/// `GET /v/<token>/<id>[?start=<seconds>]` for a video of the catalogs or one of `own`, asked to
/// this very host. Anything else is an error without content. The host check stops pages of other sites from reaching the server
/// through a name that resolves to this machine.
fn respond(head: &str, address: &Address, catalog: &ExerciseCatalog, own: &OwnVideos) -> Answer {
    let mut lines = head.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (method, target, version) = (request.next(), request.next(), request.next());
    if !matches!(version, Some("HTTP/1.1" | "HTTP/1.0")) || request.next().is_some() {
        return Answer::empty(400, "Bad Request");
    }
    let hosts: Vec<&str> = lines
        .filter_map(|l| l.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim())
        .collect();
    if hosts != [format!("localhost:{}", address.port)] {
        return Answer::empty(403, "Forbidden");
    }
    if method != Some("GET") {
        return Answer::empty(405, "Method Not Allowed");
    }
    let known = target
        .and_then(|t| t.strip_prefix("/v/"))
        .and_then(|t| t.strip_prefix(address.token.as_str())?.strip_prefix('/'))
        .and_then(with_start)
        .filter(|(id, _)| is_youtube_id(id))
        .filter(|(id, _)| {
            catalog
                .exercises
                .iter()
                .flat_map(|e| e.tutorials())
                .any(|t| t.youtube_id == *id)
                || is_documentary_video(id)
                || own.has(id)
        });
    match known {
        Some((id, start)) => Answer {
            status: 200,
            reason: "OK",
            body: page(id, start),
        },
        None => Answer::empty(404, "Not Found"),
    }
}

/// Splits `<id>?start=<seconds>`. Any other parameter makes the address unknown.
fn with_start(target: &str) -> Option<(&str, u32)> {
    let Some((id, query)) = target.split_once('?') else {
        return Some((target, 0));
    };
    let seconds = query.strip_prefix("start=")?;
    let valid = !seconds.is_empty()
        && seconds.len() <= MAX_START_DIGITS
        && seconds.bytes().all(|b| b.is_ascii_digit());
    valid.then(|| seconds.parse().ok().map(|s| (id, s)))?
}

/// `id` has the shape of a video id, so it needs no escaping.
fn page(id: &str, start: u32) -> String {
    let start = match start {
        0 => String::new(),
        s => format!("&amp;start={s}"),
    };
    format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><title>Tutorial</title>\
         <style>html,body{{margin:0;height:100%;background:#000}}iframe{{display:block;width:100%;height:100%;border:0}}</style></head>\
         <body><iframe src=\"https://www.youtube-nocookie.com/embed/{id}?autoplay=1&amp;rel=0&amp;playsinline=1&amp;hl=es{start}\" title=\"Vídeo de YouTube\" \
         allow=\"autoplay; encrypted-media; picture-in-picture; fullscreen\" allowfullscreen \
         referrerpolicy=\"strict-origin-when-cross-origin\"></iframe></body></html>"
    )
}

pub(crate) fn videos_off() -> AppError {
    ValidationError::new(
        "online_videos",
        "Los vídeos de internet están desactivados en Ajustes.",
    )
    .into()
}

/// The video of the catalog, only if it is one of that exercise.
fn tutorial_of(exercise_id: &str, youtube_id: &str) -> Result<&'static Tutorial, AppError> {
    ExerciseCatalog::bundled()
        .exercise(exercise_id)
        .and_then(|e| e.tutorials().find(|t| t.youtube_id == youtube_id))
        .ok_or_else(|| {
            ValidationError::new("youtube_id", "Este ejercicio no tiene ese tutorial.").into()
        })
}

impl AppState {
    pub fn app_preferences(&self) -> Result<AppPreferences, AppError> {
        Ok(self.db()?.app_preferences()?)
    }

    pub fn save_app_preferences(
        &self,
        p: AppPreferences,
        now: &str,
    ) -> Result<AppPreferences, AppError> {
        self.db()?.save_app_preferences(&p, now)?;
        self.tutorials
            .enabled
            .store(p.online_videos, Ordering::SeqCst);
        Ok(p)
    }

    fn allowed_tutorial(
        &self,
        exercise_id: &str,
        youtube_id: &str,
    ) -> Result<&'static Tutorial, AppError> {
        if !self.app_preferences()?.online_videos {
            return Err(videos_off());
        }
        tutorial_of(exercise_id, youtube_id)
    }

    /// Address of the local page for a video of one of the catalogs of the app.
    pub(crate) fn player_url(&self, youtube_id: &str) -> Result<String, AppError> {
        if !self.app_preferences()?.online_videos {
            return Err(videos_off());
        }
        let Address { port, token } = self.tutorials.address()?;
        self.tutorials.enabled.store(true, Ordering::SeqCst);
        // Turned off at the same time in Settings: the last word is what is stored.
        if !self.app_preferences()?.online_videos {
            self.tutorials.enabled.store(false, Ordering::SeqCst);
            return Err(videos_off());
        }
        Ok(format!("http://localhost:{port}/v/{token}/{youtube_id}"))
    }

    /// Address of the local page for a video of one of the user's sources, from a second on.
    /// `youtube_id` comes from the database, never from the WebView.
    pub(crate) fn own_player_url(&self, youtube_id: &str, start: u32) -> Result<String, AppError> {
        if !is_youtube_id(youtube_id) {
            return Err(AppError::internal());
        }
        let url = self.player_url(youtube_id)?;
        self.tutorials.own.allow(youtube_id);
        Ok(match start {
            0 => url,
            s => format!("{url}?start={s}"),
        })
    }

    /// Address of the local page that plays one of the tutorials of an exercise.
    pub fn tutorial_url(&self, exercise_id: &str, youtube_id: &str) -> Result<String, AppError> {
        self.player_url(&self.allowed_tutorial(exercise_id, youtube_id)?.youtube_id)
    }

    /// Address of the tutorial on YouTube, to open it in the browser.
    pub fn tutorial_page(&self, exercise_id: &str, youtube_id: &str) -> Result<String, AppError> {
        let t = self.allowed_tutorial(exercise_id, youtube_id)?;
        Ok(format!("https://www.youtube.com/watch?v={}", t.youtube_id))
    }
}

#[tauri::command]
pub fn get_app_preferences(state: State<'_, AppState>) -> Result<AppPreferences, AppError> {
    state.app_preferences()
}

#[tauri::command]
pub fn save_app_preferences(
    state: State<'_, AppState>,
    input: AppPreferences,
) -> Result<AppPreferences, AppError> {
    state.save_app_preferences(input, &now_utc())
}

#[tauri::command]
pub fn get_tutorial_url(
    state: State<'_, AppState>,
    exercise_id: String,
    youtube_id: String,
) -> Result<String, AppError> {
    state.tutorial_url(&exercise_id, &youtube_id)
}

#[tauri::command]
pub fn open_tutorial_in_browser(
    state: State<'_, AppState>,
    exercise_id: String,
    youtube_id: String,
) -> Result<(), AppError> {
    open_in_browser(&state.tutorial_page(&exercise_id, &youtube_id)?)
}

/// Only with an address of the catalogs of the app or with a web link the user saved in a source,
/// both read in Rust: never with one that comes from the WebView.
pub(crate) fn open_in_browser(url: &str) -> Result<(), AppError> {
    open::that_detached(url).map_err(|e| {
        eprintln!("[body-os] cannot open the browser: {e}");
        AppError::unavailable("No se ha podido abrir el navegador.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppErrorKind;
    use body_os_storage::Db;

    const PORT: u16 = 4321;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    /// A video of a source that was asked for.
    const OWN: &str = "OWNVIDEO_01";

    fn ask(head: &str) -> Answer {
        let address = Address {
            port: PORT,
            token: TOKEN.into(),
        };
        let own = OwnVideos::default();
        own.allow(OWN);
        respond(head, &address, ExerciseCatalog::bundled(), &own)
    }

    /// The tutorials of the squat, which has more than one.
    fn squats() -> Vec<&'static str> {
        let squat = ExerciseCatalog::bundled()
            .exercise("barbell-back-squat")
            .unwrap();
        squat.tutorials().map(|t| t.youtube_id.as_str()).collect()
    }

    fn squat() -> &'static str {
        squats()[0]
    }

    fn state() -> AppState {
        AppState::new(Db::open_in_memory())
    }

    #[test]
    fn serves_only_the_player_page_of_a_catalog_video() {
        let a = ask(&format!(
            "GET /v/{TOKEN}/{} HTTP/1.1\r\nHost: localhost:{PORT}\r\nAccept: */*",
            squat()
        ));
        assert_eq!(a.status, 200);
        assert!(a.body.contains(&format!(
            "https://www.youtube-nocookie.com/embed/{}?",
            squat()
        )));
        assert!(!a.body.contains("<script"));
        let http = a.to_http();
        assert!(http.contains("default-src 'none'; frame-src https://www.youtube-nocookie.com;"));
        assert!(http.contains("Referrer-Policy: strict-origin-when-cross-origin"));
        assert!(http.contains(&format!("Content-Length: {}\r\n", a.body.len())));
    }

    #[test]
    fn serves_the_documentaries_of_aprender_too() {
        let id = body_os_learn::domain::documentary::catalog()
            .unwrap()
            .items
            .iter()
            .find_map(crate::learn::youtube_id)
            .unwrap();
        let a = ask(&format!(
            "GET /v/{TOKEN}/{id} HTTP/1.1\r\nHost: localhost:{PORT}"
        ));
        assert_eq!(a.status, 200);
        assert!(a.body.contains(&format!("/embed/{id}?")));
    }

    #[test]
    fn unknown_videos_and_paths_are_404_without_content() {
        for target in [
            &format!("/v/{TOKEN}/AAAAAAAAAAA"),
            &format!("/v/{TOKEN}/"),
            &format!("/v/{TOKEN}{}", squat()),
            &format!("/v/{}", squat()),
            &format!("/v/{}/{}", "0".repeat(32), squat()),
            "/v/",
            "/",
            "/v/../v",
            &format!("/v/{TOKEN}/\"><script>"),
            "/favicon.ico",
        ] {
            let a = ask(&format!("GET {target} HTTP/1.1\r\nHost: localhost:{PORT}"));
            assert_eq!((a.status, a.body.as_str()), (404, ""), "{target}");
        }
        let with_query = format!(
            "GET /v/{TOKEN}/{}?x=1 HTTP/1.1\r\nHost: localhost:{PORT}",
            squat()
        );
        assert_eq!(ask(&with_query).status, 404);
    }

    #[test]
    fn other_hosts_methods_and_malformed_requests_are_rejected() {
        let path = format!("/v/{TOKEN}/{}", squat());
        for host in [
            "Host: example.com".to_string(),
            "Host: localhost".into(),
            format!("Host: 127.0.0.1:{PORT}"),
            format!("Host: localhost:{PORT}\r\nHost: example.com"),
            "Accept: */*".into(),
        ] {
            let a = ask(&format!("GET {path} HTTP/1.1\r\n{host}"));
            assert_eq!((a.status, a.body.as_str()), (403, ""), "{host}");
        }
        for method in ["POST", "HEAD", "OPTIONS"] {
            let a = ask(&format!(
                "{method} {path} HTTP/1.1\r\nHost: localhost:{PORT}"
            ));
            assert_eq!(a.status, 405, "{method}");
        }
        for head in ["", "GET", "hola mundo", "GET /v/x HTTP/1.1 extra"] {
            assert_eq!(ask(head).status, 400, "{head}");
        }
    }

    #[test]
    fn oversized_or_unfinished_requests_get_no_answer() {
        let long = vec![b'a'; MAX_REQUEST * 2];
        assert_eq!(read_head(&mut long.as_slice()), None);
        assert_eq!(read_head(&mut b"GET / HTTP/1.1\r\n".as_slice()), None);
        assert_eq!(
            read_head(&mut b"GET / HTTP/1.1\r\n\r\nrest".as_slice()).as_deref(),
            Some("GET / HTTP/1.1")
        );
    }

    fn fetch(url: &str) -> String {
        let rest = url.strip_prefix("http://localhost:").unwrap();
        let (port, path) = rest.split_once('/').unwrap();
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port.parse().unwrap())).unwrap();
        write!(s, "GET /{path} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn the_bridge_starts_once_and_follows_the_switch() {
        let s = state();
        assert_eq!(*s.tutorials.address.lock().unwrap(), None);
        let url = s.tutorial_url("barbell-back-squat", squat()).unwrap();
        assert!(fetch(&url).starts_with("HTTP/1.1 200 OK"));
        assert_eq!(s.tutorial_url("barbell-back-squat", squat()).unwrap(), url);

        s.save_app_preferences(
            AppPreferences {
                online_videos: false,
            },
            "2026-12-23T10:00:00Z",
        )
        .unwrap();
        assert!(fetch(&url).starts_with("HTTP/1.1 404"));
        for r in [
            s.tutorial_url("barbell-back-squat", squat()),
            s.tutorial_page("barbell-back-squat", squat()),
        ] {
            assert_eq!(r.unwrap_err().field.as_deref(), Some("online_videos"));
        }
    }

    #[test]
    fn a_video_of_a_source_plays_from_its_minute() {
        let get = |target: &str| {
            ask(&format!(
                "GET /v/{TOKEN}/{target} HTTP/1.1\r\nHost: localhost:{PORT}"
            ))
        };
        let page = get(&format!("{OWN}?start=750"));
        assert_eq!(page.status, 200);
        assert!(page.body.contains(&format!("/embed/{OWN}?autoplay=1")));
        assert!(page.body.contains("&amp;start=750\""));
        assert!(!get(OWN).body.contains("start="));
        for bad in [
            "NOTASKED_01",
            "OWNVIDEO_01?start=",
            "OWNVIDEO_01?start=-1",
            "OWNVIDEO_01?start=1234567",
            "OWNVIDEO_01?start=1&autoplay=0",
            "OWNVIDEO_01?origin=https://example.com",
            "OWNVIDEO_01?start=1\"",
        ] {
            assert_eq!(get(bad).status, 404, "{bad}");
        }
    }

    #[test]
    fn connections_are_counted_and_given_back() {
        let open = Arc::new(AtomicUsize::new(0));
        let mut slots: Vec<Slot> = (0..MAX_CONNECTIONS)
            .map(|_| Slot::take(&open).unwrap())
            .collect();
        assert!(Slot::take(&open).is_none());
        slots.pop();
        assert!(Slot::take(&open).is_some());
        drop(slots);
        assert_eq!(open.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unknown_exercises_have_no_tutorial_and_are_a_validation_error() {
        let s = state();
        for id in ["nope", "custom-1", squat()] {
            assert_eq!(
                s.tutorial_url(id, squat()).unwrap_err().kind,
                AppErrorKind::Validation
            );
        }
        assert_eq!(*s.tutorials.address.lock().unwrap(), None);
        assert_eq!(
            s.tutorial_page("barbell-back-squat", squat()).unwrap(),
            format!("https://www.youtube.com/watch?v={}", squat())
        );
    }

    #[test]
    fn every_tutorial_of_an_exercise_plays_and_those_of_others_do_not() {
        let s = state();
        assert_eq!(squats().len(), 2);
        for id in squats() {
            let url = s.tutorial_url("barbell-back-squat", id).unwrap();
            assert!(url.ends_with(id));
            assert!(fetch(&url).starts_with("HTTP/1.1 200 OK"), "{id}");
            assert!(s
                .tutorial_page("barbell-back-squat", id)
                .unwrap()
                .ends_with(id));
        }
        for id in squats() {
            for r in [
                s.tutorial_url("push-up", id),
                s.tutorial_page("push-up", id),
            ] {
                assert_eq!(r.unwrap_err().field.as_deref(), Some("youtube_id"));
            }
        }
        for bad in ["", "AAAAAAAAAAA", "../x", "https://example.com"] {
            assert!(s.tutorial_url("barbell-back-squat", bad).is_err(), "{bad}");
        }
    }
}
