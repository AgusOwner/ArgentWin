//! Synced lyrics for the playing song, looked up off the main thread on
//! three services at once: lrclib.net, Unison (Better Lyrics' community
//! lyrics, unison.betterlyrics.org) and the Better Lyrics API
//! (api.betterlyrics.org, by boidushya). Lyrics timed word by word win over
//! those timed by lines. Only the title, the artist, the album and the
//! length are sent, and only while the user has the lyrics island on.
//! Results (found or not) are kept for the session, so a song is looked up
//! once.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

use norbanner_core::lyrics::{self, Line};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Networking::WinHttp::{
            INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetTimeouts,
        },
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::{HSTRING, PCWSTR, w},
};

const LRCLIB: &str = "lrclib.net";
const UNISON: &str = "unison.betterlyrics.org";
const BETTER_LYRICS: &str = "api.betterlyrics.org";
/// Unison versions fetched to choose from; each is a request.
const UNISON_TRIES: usize = 3;
/// How long the other services may still take once one has the lyrics.
const PATIENCE: Duration = Duration::from_millis(2500);
/// lrclib asks clients to name themselves.
const AGENT: PCWSTR = w!("Norbanner (https://github.com/NobodyNot543/Norbanner)");
/// Lyric files are small; anything bigger is not one.
// A search answers with every version of the song, each with its plain and
// its synced lyrics: 600 KB for a popular song is common.
const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Which song a lookup is for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// Helps choose between versions of the song.
    pub album: String,
    /// The recording's length in whole seconds. Part of the key: right
    /// after a song change a player can report the new title with the old
    /// song's length, and that lookup must not stand in for the real one.
    pub seconds: u64,
}

/// One service's lyrics for a song: which of [`SOURCES`], and its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub source: usize,
    pub lines: Arc<Vec<Line>>,
}

/// A finished lookup: what each service has for the song (nothing when it
/// has no synced lyrics), or `Err` when a service could not be reached,
/// which is tried again later.
pub type Found = (Song, Result<Vec<Version>, ()>);

/// A song to look up.
struct Request {
    song: Song,
    length: Option<Duration>,
    /// Wait for every service, however slow: one of them was asked for.
    patient: bool,
}

/// A song already looked up.
struct Known {
    versions: Vec<Version>,
    /// Which version [`best`] prefers.
    auto: usize,
}

pub struct Fetcher {
    requests: SyncSender<Request>,
    results: Arc<Mutex<Vec<Found>>>,
    cache: HashMap<Song, Known>,
    pending: Option<Song>,
    /// The song whose last lookups failed, how many in a row, and when the
    /// next may start. Without a wait, each failure would start another at
    /// once for as long as there is no network.
    failed: Option<(Song, u32, Instant)>,
    chosen: Chosen,
}

/// How long to wait after `failures` failed lookups in a row.
fn retry_after(failures: u32) -> Duration {
    Duration::from_secs((5 << failures.saturating_sub(1).min(4)).min(60))
}

impl Fetcher {
    /// Starts the worker; it posts `message` to `hwnd` when a lookup ends.
    pub fn start(hwnd: HWND, message: u32) -> Option<Self> {
        let (requests, inbox) = mpsc::sync_channel(1);
        let results = Arc::new(Mutex::new(Vec::new()));
        let window = hwnd.0 as isize;
        {
            let results = results.clone();
            thread::Builder::new()
                .name("norbanner-lyrics".into())
                .spawn(move || run(&inbox, &results, window, message))
                .ok()?;
        }
        Some(Self {
            requests,
            results,
            cache: HashMap::new(),
            pending: None,
            failed: None,
            chosen: Chosen::load(),
        })
    }

    /// The lyrics for `song` if they are known; otherwise starts a lookup
    /// (one at a time) and returns `None` until it ends. Called again while
    /// the song plays, it starts the lookup once the worker is free.
    pub fn get(&mut self, song: &Song, length: Option<Duration>) -> Option<Option<Arc<Vec<Line>>>> {
        if let Some(known) = self.cache.get(song) {
            let version = known.version(self.chosen.get(song));
            return Some(version.map(|version| version.lines.clone()));
        }
        let waits = self
            .failed
            .as_ref()
            .is_some_and(|(failed, _, until)| failed == song && Instant::now() < *until);
        if !waits {
            self.look_up(song, length, self.chosen.get(song).is_some());
        }
        None
    }

    /// Looks `song` up again, waiting for every service; what is known of it
    /// stays until the answers come.
    pub fn again(&mut self, song: &Song, length: Option<Duration>) {
        self.look_up(song, length, true);
    }

    fn look_up(&mut self, song: &Song, length: Option<Duration>, patient: bool) {
        let request = Request {
            song: song.clone(),
            length,
            patient,
        };
        if self.pending.as_ref() != Some(song) && self.requests.try_send(request).is_ok() {
            self.pending = Some(song.clone());
        }
    }

    /// What each service has for `song`, and which of them is preferred when
    /// the user has not chosen; `None` while it is not known.
    pub fn versions(&self, song: &Song) -> Option<(&[Version], usize)> {
        self.cache
            .get(song)
            .map(|known| (known.versions.as_slice(), known.auto))
    }

    /// The service the user chose for `song`.
    pub fn chosen(&self, song: &Song) -> Option<usize> {
        self.chosen.get(song)
    }

    /// Takes `song`'s lyrics from that service from now on, or from the
    /// preferred one (`None`).
    pub fn choose(&mut self, song: &Song, source: Option<usize>) {
        self.chosen.set(song, source);
        self.chosen.save();
    }

    /// Takes every finished lookup: found or not found go into the cache;
    /// a song whose lookup failed (no network, the service too slow) is
    /// left out, so asking again looks it up again.
    pub fn collect(&mut self) {
        let finished = self
            .results
            .lock()
            .map(|mut results| std::mem::take(&mut *results))
            .unwrap_or_default();
        for (song, outcome) in finished {
            if self.pending.as_ref() == Some(&song) {
                self.pending = None;
            }
            match outcome {
                Ok(mut versions) => {
                    self.failed = None;
                    // Looked up again: a service that does not answer this
                    // time does not take away what it gave before.
                    if let Some(known) = self.cache.remove(&song) {
                        for old in known.versions {
                            if versions.iter().all(|new| new.source != old.source) {
                                versions.push(old);
                            }
                        }
                        versions.sort_by_key(|version| version.source);
                    }
                    if versions.is_empty() {
                        norbanner_shell::log::line(&format!(
                            "lyrics: no synced lyrics for \"{}\" by {}",
                            song.title, song.artist
                        ));
                    }
                    let auto = best(&versions);
                    self.cache.insert(song, Known { versions, auto });
                }
                Err(()) => {
                    norbanner_shell::log::line(&format!(
                        "lyrics: lookup failed for \"{}\" by {}; will try again",
                        song.title, song.artist
                    ));
                    let before = self.failed.take().filter(|(failed, ..)| *failed == song);
                    let failures = before.map_or(0, |(_, n, _)| n) + 1;
                    self.failed = Some((song, failures, Instant::now() + retry_after(failures)));
                }
            }
        }
    }
}

impl Known {
    /// The chosen service's version, or the preferred one when nothing was
    /// chosen or that service has nothing.
    fn version(&self, chosen: Option<usize>) -> Option<&Version> {
        self.versions
            .iter()
            .find(|version| Some(version.source) == chosen)
            .or_else(|| self.versions.get(self.auto))
    }
}

/// How many songs' choices are kept; the oldest go first.
const CHOICES: usize = 500;

/// The service the user chose for a song, kept between sessions: `(title,
/// artist, service)`, the latest last.
#[derive(Default)]
struct Chosen(Vec<(String, String, String)>);

impl Chosen {
    fn path() -> std::path::PathBuf {
        norbanner_config::data_dir().join("lyrics.json")
    }

    fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map(Self)
            .unwrap_or_default()
    }

    fn save(&self) {
        let path = Self::path();
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let written = serde_json::to_vec(&self.0)
            .map_err(std::io::Error::other)
            .and_then(|json| std::fs::write(&path, json));
        if let Err(error) = written {
            norbanner_shell::log::line(&format!("lyrics: choice not saved: {error}"));
        }
    }

    fn get(&self, song: &Song) -> Option<usize> {
        let (_, _, service) = self
            .0
            .iter()
            .find(|(title, artist, _)| *title == song.title && *artist == song.artist)?;
        SOURCES.iter().position(|(name, _)| name == service)
    }

    fn set(&mut self, song: &Song, source: Option<usize>) {
        self.0
            .retain(|(title, artist, _)| *title != song.title || *artist != song.artist);
        if let Some((name, _)) = source.and_then(|source| SOURCES.get(source)) {
            let name = (*name).to_string();
            self.0.push((song.title.clone(), song.artist.clone(), name));
        }
        let extra = self.0.len().saturating_sub(CHOICES);
        self.0.drain(..extra);
    }
}

fn run(inbox: &Receiver<Request>, results: &Mutex<Vec<Found>>, window: isize, message: u32) {
    while let Ok(request) = inbox.recv() {
        let outcome = lookup(&request.song, request.length, request.patient);
        if let Ok(mut queue) = results.lock() {
            queue.push((request.song, outcome));
        }
        // SAFETY: Posts a notification by value to the shell's own window.
        unsafe {
            let _ = PostMessageW(Some(HWND(window as *mut _)), message, WPARAM(0), LPARAM(0));
        }
    }
}

pub type Source = fn(&Song, Option<Duration>) -> Result<Option<Vec<Line>>, ()>;

/// Where lyrics come from, the most trusted first.
pub const SOURCES: [(&str, Source); 3] = [
    ("LRCLIB", lrclib),
    ("Unison", unison),
    ("Better Lyrics", better_lyrics),
];

/// Looks the song up under each name it may have until one has lyrics. The
/// lookup fails (tried again later) only when a service could not be
/// reached and none found the lyrics.
fn lookup(song: &Song, length: Option<Duration>, patient: bool) -> Result<Vec<Version>, ()> {
    let mut failed = false;
    let has_album = !song.album.trim().is_empty();
    for (title, artist) in lyrics::names(&song.title, &song.artist, has_album) {
        let named = Song {
            title,
            artist,
            ..song.clone()
        };
        match ask_all(&named, length, patient) {
            Ok(versions) if versions.is_empty() => {}
            Ok(versions) => return Ok(versions),
            Err(()) => failed = true,
        }
    }
    if failed { Err(()) } else { Ok(Vec::new()) }
}

/// Asks every service at once, and once one answers with lyrics gives the
/// others a moment more (all they need, if `patient`): theirs may have word
/// times.
fn ask_all(song: &Song, length: Option<Duration>, patient: bool) -> Result<Vec<Version>, ()> {
    let (answers, inbox) = mpsc::channel();
    for (i, (_, source)) in SOURCES.into_iter().enumerate() {
        let (answers, song) = (answers.clone(), song.clone());
        // Not waited for: one that is too late finds nobody listening. If it
        // can't start, its sender goes with it and nobody waits for it.
        let _ = thread::Builder::new()
            .name("norbanner-lyrics-source".into())
            .spawn(move || answers.send((i, source(&song, length))));
    }
    drop(answers);
    let mut found = Vec::new();
    let mut failed = false;
    let mut until: Option<Instant> = None;
    loop {
        let answer = match until {
            None => inbox.recv().ok(),
            Some(until) => inbox
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .ok(),
        };
        match answer {
            None => break,
            Some((i, Ok(Some(lines)))) => {
                found.push(Version {
                    source: i,
                    lines: Arc::new(lines),
                });
                if !patient {
                    until.get_or_insert_with(|| Instant::now() + PATIENCE);
                }
            }
            Some((_, Ok(None))) => {}
            Some((_, Err(()))) => failed = true,
        }
    }
    if found.is_empty() && failed {
        return Err(());
    }
    found.sort_by_key(|version| version.source);
    Ok(found)
}

/// Which version to show when the user has not chosen, of those the services
/// gave (the most trusted first): the first with real word times, as long as
/// it fits the same recording as the most trusted one; otherwise that one.
fn best(versions: &[Version]) -> usize {
    versions
        .iter()
        .position(|version| {
            lyrics::word_timed(&version.lines) && lyrics::agree(&versions[0].lines, &version.lines)
        })
        .unwrap_or(0)
}

/// Looks the song up on lrclib as lyric services name it (players add "(Official
/// Video)", "Artist - " and guest lists that the services do not have):
/// first by title and main artist, then with a general search, then with
/// the player's own words. [`lyrics::pick`] chooses among the versions with
/// synced lyrics each time; the first search that yields one wins.
fn lrclib(song: &Song, length: Option<Duration>) -> Result<Option<Vec<Line>>, ()> {
    let title = lyrics::clean_title(&song.title, &song.artist);
    let artist = lyrics::main_artist(&song.artist);
    if title.is_empty() {
        return Ok(None);
    }
    let mut searches = Vec::new();
    let mut by_fields = format!("/api/search?track_name={}", encode(&title));
    if !artist.is_empty() {
        by_fields.push_str(&format!("&artist_name={}", encode(&artist)));
    }
    searches.push(by_fields);
    searches.push(format!(
        "/api/search?q={}",
        encode(format!("{title} {artist}").trim())
    ));
    if title != song.title.trim() || artist != song.artist.trim() {
        let mut raw = format!("/api/search?track_name={}", encode(song.title.trim()));
        if !song.artist.trim().is_empty() {
            raw.push_str(&format!("&artist_name={}", encode(song.artist.trim())));
        }
        searches.push(raw);
    }
    let artist_lower = artist.to_lowercase();
    // A search that could not reach the service makes the whole lookup a
    // failure (tried again later) unless another one found the lyrics.
    let mut failed = false;
    let found = searches.iter().find_map(|path| {
        let body = match get(LRCLIB, path) {
            Ok(Some(body)) => body,
            Ok(None) => return None,
            Err(()) => {
                failed = true;
                return None;
            }
        };
        let results: Vec<serde_json::Value> = serde_json::from_slice(&body).ok()?;
        let mut versions = Vec::new();
        let mut candidates = Vec::new();
        for result in &results {
            // A general search also finds other artists' songs of that name.
            let theirs = result
                .get("artistName")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_lowercase();
            if !artist_lower.is_empty() && !theirs.contains(&artist_lower) {
                continue;
            }
            let Some(lines) = result
                .get("syncedLyrics")
                .and_then(serde_json::Value::as_str)
                .map(lyrics::parse)
                .filter(|lines| !lines.is_empty())
            else {
                continue;
            };
            candidates.push(lyrics::Candidate {
                duration: result.get("duration").and_then(serde_json::Value::as_f64),
                album: result
                    .get("albumName")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                first: lines[0].at,
            });
            versions.push(lines);
        }
        let chosen = lyrics::pick(
            &candidates,
            length.map(|length| length.as_secs_f64()),
            &song.album,
        )?;
        Some(versions.swap_remove(chosen))
    });
    match found {
        Some(lines) => Ok(Some(lines)),
        None if failed => Err(()),
        None => Ok(None),
    }
}

/// A string field of a JSON object, or "".
fn field<'a>(value: &'a serde_json::Value, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
}

/// Unison, Better Lyrics' community lyrics: a search by title and artist,
/// then the best-rated synced versions of that title by that artist, of
/// which [`lyrics::pick`] chooses the one that fits the song's length.
fn unison(song: &Song, length: Option<Duration>) -> Result<Option<Vec<Line>>, ()> {
    let title = lyrics::clean_title(&song.title, &song.artist);
    let artist = lyrics::main_artist(&song.artist);
    if title.is_empty() {
        return Ok(None);
    }
    let path = format!(
        "/lyrics/search?q={}",
        encode(format!("{title} {artist}").trim())
    );
    let Some(body) = get(UNISON, &path)? else {
        return Ok(None);
    };
    let Ok(found) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return Ok(None);
    };
    let (title_lower, artist_lower) = (title.to_lowercase(), artist.to_lowercase());
    let mut entries: Vec<&serde_json::Value> = found
        .get("data")
        .and_then(serde_json::Value::as_array)
        .map(|data| data.iter().collect())
        .unwrap_or_default();
    // Other artists' songs and covers come up too, and unsynced texts.
    entries.retain(|entry| {
        let theirs = field(entry, "artist");
        let name = lyrics::clean_title(field(entry, "song"), theirs);
        field(entry, "syncType") != "plain"
            && (artist_lower.is_empty() || theirs.to_lowercase().contains(&artist_lower))
            && name.to_lowercase() == title_lower
    });
    let score = |entry: &serde_json::Value| {
        entry
            .get("effectiveScore")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    entries.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let mut versions = Vec::new();
    let mut candidates = Vec::new();
    for entry in entries.into_iter().take(UNISON_TRIES) {
        let Some(id) = entry.get("id").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        let Some(body) = get(UNISON, &format!("/lyrics/{id}"))? else {
            continue;
        };
        let Some(data) = serde_json::from_slice::<serde_json::Value>(&body)
            .ok()
            .and_then(|value| value.get("data").cloned())
        else {
            continue;
        };
        let text = field(&data, "lyrics");
        let lines = match field(&data, "format") {
            "ttml" => lyrics::parse_ttml(text),
            "lrc" => lyrics::parse(text),
            _ => continue,
        };
        if lines.is_empty() {
            continue;
        }
        candidates.push(lyrics::Candidate {
            duration: entry.get("duration").and_then(serde_json::Value::as_f64),
            album: field(&data, "album").to_string(),
            first: lines[0].at,
        });
        versions.push(lines);
    }
    Ok(
        lyrics::pick(&candidates, length.map(|l| l.as_secs_f64()), &song.album)
            .map(|chosen| versions.swap_remove(chosen)),
    )
}

/// The Better Lyrics API, which matches the song by title, artist, album
/// and length itself and answers with TTML. Without a key it only serves
/// the songs it already has; any other is "not found".
fn better_lyrics(song: &Song, length: Option<Duration>) -> Result<Option<Vec<Line>>, ()> {
    let title = lyrics::clean_title(&song.title, &song.artist);
    let artist = lyrics::main_artist(&song.artist);
    if title.is_empty() || artist.is_empty() {
        return Ok(None);
    }
    let mut path = format!("/getLyrics?s={}&a={}", encode(&title), encode(&artist));
    if !song.album.trim().is_empty() {
        path.push_str(&format!("&al={}", encode(song.album.trim())));
    }
    if let Some(length) = length.filter(|l| !l.is_zero()) {
        path.push_str(&format!("&d={}", length.as_secs_f64().round() as u64));
    }
    let Some(body) = get(BETTER_LYRICS, &path)? else {
        return Ok(None);
    };
    Ok(serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .map(|value| lyrics::parse_ttml(field(&value, "ttml")))
        .filter(|lines| !lines.is_empty()))
}

/// Percent-encodes a query value.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: The handle came from WinHTTP and is closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// An HTTPS GET of `path` on `host`: the body of a 200 response,
/// `Ok(None)` for any other answer (nothing there), `Err` when the service
/// could not be reached or did not answer in time.
pub(crate) fn get(host: &str, path: &str) -> Result<Option<Vec<u8>>, ()> {
    get_with_timeout(host, path, 8000)
}

/// A shorter timeout for small, latency-sensitive requests such as weather.
pub(crate) fn get_with_timeout(
    host: &str,
    path: &str,
    timeout_ms: i32,
) -> Result<Option<Vec<u8>>, ()> {
    match request(host, path, timeout_ms, MAX_BYTES) {
        Some((200, body)) => Ok(Some(body)),
        Some(_) => Ok(None),
        None => Err(()),
    }
}

/// A larger download, of up to `most` bytes.
pub(crate) fn get_large(host: &str, path: &str, most: usize) -> Option<Vec<u8>> {
    match request(host, path, 10_000, most) {
        Some((200, body)) => Some(body),
        _ => None,
    }
}

/// The status and, for a 200, the body; `None` on a transport failure.
fn request(host: &str, path: &str, timeout_ms: i32, most: usize) -> Option<(u32, Vec<u8>)> {
    // SAFETY: Plain WinHTTP calls on handles owned by this function; each
    // buffer outlives the call that fills it.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            AGENT,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        // The service can take several seconds to search.
        WinHttpSetTimeouts(
            session.0,
            timeout_ms,
            timeout_ms,
            timeout_ms,
            timeout_ms.saturating_mul(2),
        )
        .ok()?;
        let host = HSTRING::from(host);
        let connection = Handle::new(WinHttpConnect(
            session.0,
            &host,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let object = HSTRING::from(path);
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &object,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &raw mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            return Some((status, Vec::new()));
        }
        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &raw mut available).ok()?;
            if available == 0 {
                break;
            }
            let start = body.len();
            if start + available as usize > most {
                return None;
            }
            body.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                body[start..].as_mut_ptr().cast(),
                available,
                &raw mut read,
            )
            .ok()?;
            body.truncate(start + read as usize);
        }
        Some((200, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_lookup_is_not_tried_again_at_once() {
        let (requests, inbox) = mpsc::sync_channel(1);
        let mut fetcher = Fetcher {
            requests,
            results: Arc::default(),
            cache: HashMap::new(),
            pending: None,
            failed: None,
            chosen: Chosen::default(),
        };
        let song = song("Lullaby", "Someone", "", 200);
        let asked = |inbox: &Receiver<Request>| inbox.try_recv().is_ok();
        assert!(fetcher.get(&song, None).is_none());
        assert!(asked(&inbox));
        // It fails: asked again right away, as the shell does, it waits.
        if let Ok(mut results) = fetcher.results.lock() {
            results.push((song.clone(), Err(())));
        }
        fetcher.collect();
        for _ in 0..200 {
            assert!(fetcher.get(&song, None).is_none());
        }
        assert!(!asked(&inbox));
        // Asked for by the user, at once; and by itself once it has waited.
        fetcher.again(&song, None);
        assert!(asked(&inbox));
        fetcher.pending = None;
        if let Some((_, _, until)) = &mut fetcher.failed {
            *until = Instant::now();
        }
        assert!(fetcher.get(&song, None).is_none());
        assert!(asked(&inbox));
        assert_eq!(
            [1, 2, 3, 4, 5, 90].map(|n| retry_after(n).as_secs()),
            [5, 10, 20, 40, 60, 60]
        );
    }

    fn song(title: &str, artist: &str, album: &str, seconds: u64) -> Song {
        Song {
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            seconds,
        }
    }

    fn show(source: &str, found: Result<Option<Vec<Line>>, ()>) -> usize {
        match found {
            Ok(Some(lines)) => {
                let first = lines.iter().find(|l| !l.text.is_empty());
                println!(
                    "{source}: {} lines, {} with word times; first {:?} at {:?}",
                    lines.len(),
                    lines.iter().filter(|l| l.timed).count(),
                    first.map(|l| &l.text),
                    first.map(|l| l.at)
                );
                lines.len()
            }
            Ok(None) => {
                println!("{source}: not found");
                0
            }
            Err(()) => {
                println!("{source}: unreachable");
                0
            }
        }
    }

    /// The lines of the version a lookup prefers.
    fn looked_up(song: &Song, length: Option<Duration>) -> Result<Option<Vec<Line>>, ()> {
        let versions = lookup(song, length, false)?;
        Ok(versions.get(best(&versions)).map(|v| v.lines.to_vec()))
    }

    /// Asks the real services (run with `--ignored --nocapture`).
    #[test]
    #[ignore = "needs the network"]
    fn finds_lyrics_on_every_service() {
        let cases = [
            song("In the End", "Linkin Park", "Hybrid Theory", 216),
            song("Blinding Lights", "The Weeknd", "After Hours", 200),
            song("Good Things Go", "Linkin Park", "From Zero", 207),
            song("Kings & Queens", "Ava Max", "Heaven & Hell", 162),
        ];
        let mut unison_found = 0;
        let mut better_found = 0;
        for case in &cases {
            let length = Some(Duration::from_secs(case.seconds));
            println!("== {} - {}", case.artist, case.title);
            show("lrclib", lrclib(case, length));
            unison_found += show("unison", unison(case, length)).min(1);
            better_found += show("better lyrics", better_lyrics(case, length)).min(1);
            assert!(show("lookup", looked_up(case, length)) > 0);
        }
        assert!(unison_found > 0 && better_found > 0);
    }

    /// Songs from `NORBANNER_LYRICS_SONGS` ("title|artist|seconds;…"),
    /// to see which service finds each (run with `--ignored --nocapture`).
    #[test]
    #[ignore = "needs the network"]
    fn tries_listed_songs() {
        let list = std::env::var("NORBANNER_LYRICS_SONGS").unwrap_or_default();
        for item in list.split(';').filter(|s| !s.trim().is_empty()) {
            let parts: Vec<&str> = item.split('|').collect();
            let [title, artist, seconds] = parts.as_slice() else {
                continue;
            };
            let case = song(title, artist, "", seconds.parse().unwrap_or(0));
            let length = (case.seconds > 0).then(|| Duration::from_secs(case.seconds));
            println!("== {artist} - {title}");
            for (title, artist) in lyrics::names(title, artist, false) {
                let case = song(&title, &artist, "", case.seconds);
                for (name, source) in SOURCES {
                    show(name, source(&case, length));
                }
            }
            let start = Instant::now();
            show("lookup", looked_up(&case, length));
            println!("took {:?}", start.elapsed());
        }
    }

    #[test]
    fn prefers_word_times_that_fit() {
        let lines = lyrics::parse("[00:10.00]one two\n[00:12.00]three four\n[00:14.00]five six");
        let words = |second: u32| {
            lyrics::parse(&format!(
                "[00:{0}.00]<00:{0}.00>one <00:{0}.50>two\n\
                 [00:{1}.00]<00:{1}.00>three <00:{1}.50>four\n\
                 [00:{2}.00]<00:{2}.00>five <00:{2}.50>six",
                second,
                second + 2,
                second + 4
            ))
        };
        let versions = |all: Vec<Vec<Line>>| -> Vec<Version> {
            all.into_iter()
                .enumerate()
                .map(|(source, lines)| Version {
                    source,
                    lines: Arc::new(lines),
                })
                .collect()
        };
        let fitting = versions(vec![lines.clone(), words(10)]);
        assert_eq!(best(&fitting), 1);
        // Timed on another recording: the trusted one stays.
        assert_eq!(best(&versions(vec![lines, words(20)])), 0);
        assert_eq!(best(&versions(vec![words(20)])), 0);
        // The user's choice wins; a service without the song does not.
        let known = Known {
            auto: best(&fitting),
            versions: fitting,
        };
        let source = |chosen| known.version(chosen).map(|v| v.source);
        assert_eq!(source(None), Some(1));
        assert_eq!(source(Some(0)), Some(0));
        assert_eq!(source(Some(2)), Some(1));
        let nothing = Known {
            versions: Vec::new(),
            auto: 0,
        };
        assert_eq!(nothing.version(Some(0)), None);
    }

    #[test]
    fn keeps_the_choice_of_each_song() {
        let mut chosen = Chosen::default();
        let a = song("A", "Band", "", 100);
        let b = song("B", "Band", "", 100);
        chosen.set(&a, Some(1));
        chosen.set(&b, Some(2));
        chosen.set(&a, Some(0));
        assert_eq!((chosen.get(&a), chosen.get(&b)), (Some(0), Some(2)));
        chosen.set(&a, None);
        assert_eq!(chosen.get(&a), None);
        for n in 0..CHOICES {
            chosen.set(&song(&n.to_string(), "", "", 1), Some(0));
        }
        assert_eq!(chosen.0.len(), CHOICES);
        assert_eq!(chosen.get(&b), None);
    }

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode("A b&c"), "A%20b%26c");
        assert_eq!(encode("ñ"), "%C3%B1");
        assert_eq!(encode("safe-_.~"), "safe-_.~");
    }
}
