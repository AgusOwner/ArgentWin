//! Time-synced lyrics in the LRC format (`[01:02.50]a line`), as lyric
//! services return them: which line and which word is being sung at a
//! position, and which of several versions of a song to trust.
//!
//! Word timings come from enhanced LRC (`[00:01.00]<00:01.00>one <00:01.40>two`)
//! when the file has them; otherwise they are estimated by spreading the
//! line's sung time over its words by length.

use std::time::Duration;

/// A word of a line: when it starts and where it ends in the text (bytes),
/// so `&text[..end]` is everything sung once it is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub at: Duration,
    pub end: usize,
}

/// One timed line. Empty text is an instrumental gap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at: Duration,
    pub text: String,
    pub words: Vec<Word>,
    /// The word times are the file's own, not estimated.
    pub timed: bool,
}

/// Lines in time order. Metadata tags (`[ar:…]`, `[offset:…]`) and lines
/// without a timestamp are skipped; a line with several timestamps is
/// repeated at each of them.
#[must_use]
pub fn parse(lrc: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            match timestamp(&after[..end]) {
                Some(at) => stamps.push(at),
                // A metadata tag, not a timestamp: the whole line is metadata.
                None if stamps.is_empty() => {
                    rest = "";
                    break;
                }
                None => break,
            }
            rest = after[end + 1..].trim_start();
        }
        if stamps.is_empty() {
            continue;
        }
        let (text, markers) = strip_word_tags(rest);
        // Word tags are absolute times: they only fit a line sung once.
        let words = if stamps.len() == 1 {
            tagged_words(&text, &markers)
        } else {
            Vec::new()
        };
        for at in stamps {
            lines.push(Line {
                at,
                text: text.clone(),
                words: words.clone(),
                timed: !words.is_empty(),
            });
        }
    }
    lines.sort_by_key(|line| line.at);
    estimate_words(&mut lines);
    lines
}

/// The text without `<mm:ss.xx>` tags, and where each tag was (byte offset
/// in the clean text) with its time.
fn strip_word_tags(raw: &str) -> (String, Vec<(usize, Duration)>) {
    let mut text = String::with_capacity(raw.len());
    let mut markers = Vec::new();
    let mut rest = raw;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        match timestamp(&rest[open + 1..open + close]) {
            Some(at) => {
                text.push_str(&rest[..open]);
                markers.push((text.len(), at));
            }
            None => text.push_str(&rest[..=open + close]),
        }
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    // Trimming the start moves every offset back by what was removed.
    let lead = text.len() - text.trim_start().len();
    let text = text.trim().to_string();
    let markers = markers
        .into_iter()
        .map(|(at, time)| (at.saturating_sub(lead).min(text.len()), time))
        .collect();
    (text, markers)
}

/// Byte ranges of the words of `text`.
fn word_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                ranges.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        ranges.push((s, text.len()));
    }
    ranges
}

/// Each word takes the time of the last tag at or before its start.
fn tagged_words(text: &str, markers: &[(usize, Duration)]) -> Vec<Word> {
    if markers.is_empty() {
        return Vec::new();
    }
    word_ranges(text)
        .into_iter()
        .filter_map(|(start, end)| {
            let at = markers
                .iter()
                .take_while(|(offset, _)| *offset <= start)
                .last()
                .map(|(_, at)| *at)?;
            Some(Word { at, end })
        })
        .collect()
}

/// Gives lines without word tags estimated word times: the line is sung
/// over the time until the next one, or less if that gap is long (a pause
/// after it), and each word gets a share by its length.
fn estimate_words(lines: &mut [Line]) {
    for i in 0..lines.len() {
        if !lines[i].words.is_empty() || lines[i].text.is_empty() {
            continue;
        }
        let ranges = word_ranges(&lines[i].text);
        let weight = |(s, e): (usize, usize)| lines[i].text[s..e].chars().count() as f32 + 1.0;
        let total: f32 = ranges.iter().copied().map(weight).sum();
        // A line is usually sung over most of the time until the next one,
        // however slowly. Only before a long pause (an instrumental break)
        // is that time not all singing: then about 15 characters a second,
        // with room to stretch.
        let natural = 0.3 + total / 15.0;
        let gap = lines
            .get(i + 1)
            .map(|next| next.at.saturating_sub(lines[i].at).as_secs_f32());
        let sung = match gap {
            Some(gap) if gap <= 8.0 => gap * 0.92,
            Some(gap) => (gap * 0.92).min(natural * 2.0),
            None => natural * 2.0,
        }
        .max(0.05);
        let start = lines[i].at;
        let mut before = 0.0;
        let words = ranges
            .iter()
            .map(|&range| {
                let at = start + Duration::from_secs_f32(sung * before / total);
                before += weight(range);
                Word { at, end: range.1 }
            })
            .collect();
        lines[i].words = words;
    }
}

/// `mm:ss`, `mm:ss.xx`, `mm:ss.xxx` or `mm:ss:xx`.
fn timestamp(tag: &str) -> Option<Duration> {
    let (minutes, rest) = tag.split_once(':')?;
    let minutes: u64 = minutes.trim().parse().ok()?;
    let (seconds, fraction) = match rest.split_once(['.', ':']) {
        Some((seconds, fraction)) => (seconds, fraction),
        None => (rest, ""),
    };
    let seconds: u64 = seconds.trim().parse().ok()?;
    if seconds >= 60 || !fraction.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let millis = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction[..3].parse::<u64>().ok()?,
    };
    Some(Duration::from_millis(
        (minutes * 60 + seconds) * 1000 + millis,
    ))
}

/// Lines from TTML, as Unison and Better Lyrics serve them: each `<p>` is a
/// line starting at its `begin`, each timed `<span>` inside it a word (or a
/// piece of one). Background vocals (`ttm:role="x-bg"`) are left out, and a
/// pause of more than a few seconds after a line becomes an instrumental
/// gap.
#[must_use]
pub fn parse_ttml(ttml: &str) -> Vec<Line> {
    let body = ttml.find("<body").map_or(ttml, |i| &ttml[i..]);
    let mut lrc = String::new();
    let mut rest = body;
    let mut previous_end: Option<Duration> = None;
    while let Some(open) = find_tag(rest, "p") {
        let after = &rest[open..];
        let Some(head_end) = after.find('>') else {
            break;
        };
        let head = &after[..head_end];
        let Some(close) = after.find("</p>") else {
            break;
        };
        let inner = &after[head_end + 1..close];
        rest = &after[close + 4..];
        let Some(begin) = attribute(head, "begin").and_then(clock) else {
            continue;
        };
        if let Some(end) = previous_end
            && begin > end + Duration::from_secs(4)
        {
            lrc.push_str(&format!("[{}]\n", stamp(end)));
        }
        previous_end = attribute(head, "end").and_then(clock);
        lrc.push_str(&format!("[{}]", stamp(begin)));
        lrc.push_str(&line_text(inner));
        lrc.push('\n');
    }
    if let Some(end) = previous_end {
        lrc.push_str(&format!("[{}]\n", stamp(end)));
    }
    parse(&lrc)
}

/// The words of a `<p>`, each timed span prefixed with an enhanced-LRC word
/// tag; text between spans (the spaces) kept as it is.
fn line_text(inner: &str) -> String {
    let mut out = String::new();
    let mut rest = inner;
    while let Some(open) = rest.find('<') {
        out.push_str(&unescape(&rest[..open]));
        let after = &rest[open..];
        let Some(head_end) = after.find('>') else {
            break;
        };
        let head = &after[..head_end];
        rest = &after[head_end + 1..];
        if !head.starts_with("<span") {
            continue;
        }
        if head.contains("x-bg") {
            // Skip the whole background block, nested spans included.
            let mut depth = 1;
            while depth > 0 {
                let (Some(next_open), Some(next_close)) =
                    (rest.find("<span"), rest.find("</span>"))
                else {
                    rest = "";
                    break;
                };
                if next_open < next_close {
                    depth += 1;
                    rest = &rest[next_open + 5..];
                } else {
                    depth -= 1;
                    rest = &rest[next_close + 7..];
                }
            }
            continue;
        }
        if let Some(at) = attribute(head, "begin").and_then(clock) {
            out.push_str(&format!("<{}>", stamp(at)));
        }
    }
    out.push_str(&unescape(rest));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where the next `<name ` or `<name>` tag starts.
fn find_tag(text: &str, name: &str) -> Option<usize> {
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(i) = text[from..].find(&open) {
        let at = from + i;
        if matches!(
            text.as_bytes().get(at + open.len()),
            Some(b' ' | b'>' | b'\t' | b'\n')
        ) {
            return Some(at);
        }
        from = at + open.len();
    }
    None
}

/// The value of `name="…"` in a tag.
fn attribute<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = head.find(&key)? + key.len();
    let end = head[start..].find('"')?;
    Some(&head[start..start + end])
}

/// A TTML clock time: `12.3`, `1:02.5`, `01:02:03.456` or `12.3s`.
fn clock(value: &str) -> Option<Duration> {
    let value = value.trim().trim_end_matches('s');
    let mut seconds = 0.0f64;
    for part in value.split(':') {
        let n: f64 = part.parse().ok()?;
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        seconds = seconds * 60.0 + n;
    }
    Some(Duration::from_secs_f64(seconds))
}

/// `mm:ss.xxx`, as [`timestamp`] reads it.
fn stamp(at: Duration) -> String {
    let millis = at.as_millis();
    format!(
        "{:02}:{:02}.{:03}",
        millis / 60_000,
        (millis / 1000) % 60,
        millis % 1000
    )
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Whether the word times come from the file for most of the lyrics, rather
/// than being estimated. Lines of a single word (or written without spaces)
/// say nothing either way.
#[must_use]
pub fn word_timed(lines: &[Line]) -> bool {
    let several = lines.iter().filter(|line| line.words.len() > 1);
    let total = several.clone().count();
    let timed = several.filter(|line| line.timed).count();
    total >= 3 && timed * 4 >= total * 3
}

/// Whether two versions of a song's lyrics were timed on the same recording:
/// the lines they share start at about the same moment. When they share too
/// few to tell (another alphabet), their first lines have to.
#[must_use]
pub fn agree(a: &[Line], b: &[Line]) -> bool {
    // Services split long lines differently: how they begin is enough.
    let starts = |lines: &[Line]| -> Vec<(String, Duration)> {
        lines
            .iter()
            .filter(|line| !line.text.is_empty())
            .map(|line| {
                let words: Vec<String> = line.text.split_whitespace().take(3).map(bare).collect();
                (words.join(" "), line.at)
            })
            .collect()
    };
    let (a, b) = (starts(a), starts(b));
    let mut apart: Vec<Duration> = a
        .iter()
        .filter_map(|(text, at)| {
            b.iter()
                .filter(|(other, _)| other == text)
                .map(|(_, other)| other.abs_diff(*at))
                .min()
        })
        .collect();
    if apart.len() < 3 {
        return match (a.first(), b.first()) {
            (Some((_, a)), Some((_, b))) => a.abs_diff(*b) <= Duration::from_secs(2),
            _ => false,
        };
    }
    apart.sort_unstable();
    apart[apart.len() / 2] <= Duration::from_millis(800)
}

/// Only the letters and digits, in lower case: "Soda Stereo" and
/// "SodaStereo" are the same name.
fn bare(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The line being sung at `position`: the last one that has started.
#[must_use]
pub fn index_at(lines: &[Line], position: Duration) -> Option<usize> {
    lines
        .partition_point(|line| line.at <= position)
        .checked_sub(1)
}

/// How many words of `line` have started at `position`.
#[must_use]
pub fn words_at(line: &Line, position: Duration) -> usize {
    line.words.partition_point(|word| word.at <= position)
}

/// When the next line or word starts after `position`, if anything does.
#[must_use]
pub fn next_change(lines: &[Line], position: Duration) -> Option<Duration> {
    let next = lines.partition_point(|line| line.at <= position);
    let next_line = lines.get(next).map(|line| line.at);
    let next_word = next
        .checked_sub(1)
        .and_then(|current| lines[current].words.iter().find(|w| w.at > position))
        .map(|word| word.at);
    match (next_line, next_word) {
        (Some(line), Some(word)) => Some(line.min(word)),
        (line, word) => line.or(word),
    }
}

/// Words players add to a title that lyric services do not have, inside
/// brackets: `(Official Video)`, `[Lyrics]`, `(Remastered 2011)`…
const TITLE_NOISE: &[&str] = &[
    "official",
    "video",
    "audio",
    "lyric",
    "letra",
    "visualizer",
    "visualiser",
    "remaster",
    "explicit",
    "clean",
    "hd",
    "4k",
    "mv",
    "feat",
    "ft.",
    "with ",
    "prod",
];

/// The title as a lyric service would have it: bracketed additions that
/// name a video, a remaster or guests are dropped, and so is a leading
/// "Artist - " (music video titles).
#[must_use]
pub fn clean_title(title: &str, artist: &str) -> String {
    let mut out = clean_brackets(title);
    // "Title - Remastered 2011", "Title - Live" stay; only remasters go.
    if let Some((head, tail)) = out.rsplit_once(" - ")
        && tail.to_lowercase().contains("remaster")
    {
        out = head.to_string();
    }
    // "Artist - Title", as music videos are named.
    let artist = main_artist(artist).to_lowercase();
    if let Some((head, tail)) = out.split_once(" - ")
        && !artist.is_empty()
        && head.trim().to_lowercase() == artist
    {
        out = tail.to_string();
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() {
        title.trim().to_string()
    } else {
        out
    }
}

/// The title without the bracketed additions of [`TITLE_NOISE`].
fn clean_brackets(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let close = if rest[open..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(len) = rest[open..].find(close) else {
            break;
        };
        let inside = rest[open + 1..open + len].to_lowercase();
        out.push_str(&rest[..open]);
        if !TITLE_NOISE.iter().any(|noise| inside.contains(noise)) {
            out.push_str(&rest[open..=open + len]);
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    out
}

/// The first artist of a credit ("A, B & C", "A feat. B", "A x B") and
/// without YouTube's " - Topic" or "VEVO".
#[must_use]
pub fn main_artist(artist: &str) -> String {
    let mut name = artist.trim();
    for suffix in [" - Topic", "VEVO"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.trim_end();
        }
    }
    let lower = name.to_lowercase();
    let cut = [",", " & ", " x ", " feat", " ft.", " ft ", " y ", " and "]
        .iter()
        .filter_map(|sep| lower.find(sep))
        .min()
        // Lower-casing can change byte lengths; cut only on a boundary.
        .filter(|&cut| name.is_char_boundary(cut))
        .unwrap_or(name.len());
    name[..cut].trim().to_string()
}

/// What a video's title adds after the song's name, outside brackets.
const TITLE_TAILS: &[&str] = &[
    "official music video",
    "official lyric video",
    "official video",
    "official audio",
    "video oficial",
    "audio oficial",
    "lyric video",
    "con letra",
    "letra",
    "lyrics",
];

/// "Song - Live" names a version, not an artist called Song.
const VERSIONS: &[&str] = &[
    "live",
    "en vivo",
    "en directo",
    "remix",
    "mix",
    "version",
    "versión",
    "edit",
    "remaster",
    "acoustic",
    "acústic",
    "acustic",
    "instrumental",
    "demo",
    "session",
    "from ",
];

/// A song's possible names as `(title, artist)`, likeliest first. Music apps
/// say both, but a video on YouTube says "Artist - Title" and, as its
/// artist, the channel: "ArtistVEVO", or anybody's. `has_album`: the player
/// named an album, so it is a music app and its title is only a title.
#[must_use]
pub fn names(title: &str, artist: &str, has_album: bool) -> Vec<(String, String)> {
    let given = (title.trim().to_string(), artist.trim().to_string());
    let mut found = Vec::new();
    let mut video = clean_brackets(title).replace(['–', '—'], "-");
    // "Artist - Title | Official Video", "Artist - Title Letra".
    loop {
        let end = video.trim_end_matches(|c: char| c.is_whitespace() || "|-•".contains(c));
        let lower = end.to_lowercase();
        let cut = TITLE_TAILS
            .iter()
            .find_map(|tail| lower.strip_suffix(tail))
            // A song can be called "Lyrics"; lower-casing can change lengths.
            .filter(|head| head.ends_with([' ', '|']) && !head.trim().is_empty())
            .map(str::len)
            .filter(|&cut| end.is_char_boundary(cut));
        let next = end[..cut.unwrap_or(end.len())].to_string();
        let done = next == video;
        video = next;
        if done {
            break;
        }
    }
    if let Some((head, tail)) = video.split_once(" - ") {
        let (head, tail) = (main_artist(head), tail.trim());
        let (who, channel) = (bare(&head), bare(&main_artist(artist)));
        // "Queen" on "Queen Official", "Soda Stereo" on "SodaStereoVEVO".
        let same = !who.is_empty() && channel.starts_with(&who);
        let lower = tail.to_lowercase();
        let version = VERSIONS.iter().any(|word| lower.contains(word));
        let named = !who.is_empty() && !tail.is_empty();
        if named && same {
            found.push((tail.to_string(), head));
            found.push(given);
        } else if named && !has_album && !version {
            found.push(given);
            found.push((tail.to_string(), head));
        } else {
            found.push(given);
        }
    } else {
        let shorter = (video.trim().to_string(), given.1.clone());
        found.push(given);
        if !has_album && shorter.0 != clean_title(title, artist) && !shorter.0.is_empty() {
            found.push(shorter);
        }
    }
    found
}

/// A version of a song's lyrics a service offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// Its recording's length in seconds, if given.
    pub duration: Option<f64>,
    pub album: String,
    /// When its first line starts.
    pub first: Duration,
}

/// Which version to use. Volunteers time the same recording slightly
/// differently, so: keep those as long as the song (within 1.5 s if any
/// are, else within 3 s), group the ones whose
/// first line starts within a moment of each other, and take the biggest
/// group (most people agree). Ties go to the album's version, then to the
/// closest length.
///
/// When no version is within 3 s of the song (a music video with a longer
/// intro, a radio edit), the closest ones up to 20 s away are used: their
/// timing may be off by a little, which scrolling over the island corrects,
/// and that beats showing no lyrics.
#[must_use]
pub fn pick(candidates: &[Candidate], length: Option<f64>, album: &str) -> Option<usize> {
    let off = |c: &Candidate| match (length, c.duration) {
        (Some(length), Some(duration)) => (length - duration).abs(),
        _ => 0.0,
    };
    // A version as long as the song (the service rounds to the second) is
    // most likely timed on that very recording; one a few seconds off may
    // be another master with a different intro, which shifts every line.
    for limit in [1.5, 3.0] {
        let close: Vec<usize> = (0..candidates.len())
            .filter(|&i| off(&candidates[i]) <= limit)
            .collect();
        if !close.is_empty() {
            return pick_among(candidates, close, length, album);
        }
    }
    let nearest = candidates
        .iter()
        .map(off)
        .filter(|off| *off <= 20.0)
        .min_by(f64::total_cmp)?;
    let nearby = (0..candidates.len())
        .filter(|&i| off(&candidates[i]) <= nearest + 1.5)
        .collect();
    pick_among(candidates, nearby, length, album)
}

fn pick_among(
    candidates: &[Candidate],
    mut fitting: Vec<usize>,
    length: Option<f64>,
    album: &str,
) -> Option<usize> {
    let album = album.trim().to_lowercase();
    let same_album = |c: &Candidate| {
        let theirs = c.album.trim().to_lowercase();
        !album.is_empty() && (theirs == album || theirs.starts_with(&format!("{album} (")))
    };
    let off = |c: &Candidate| match (length, c.duration) {
        (Some(length), Some(duration)) => (length - duration).abs(),
        _ => 0.0,
    };
    fitting.sort_by_key(|&i| candidates[i].first);
    // Clusters of versions whose first lines start within 0.6 s.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in fitting {
        match groups.last_mut() {
            Some(group)
                if group.last().is_some_and(|&last| {
                    candidates[i].first.saturating_sub(candidates[last].first)
                        <= Duration::from_millis(600)
                }) =>
            {
                group.push(i);
            }
            _ => groups.push(vec![i]),
        }
    }
    let best_in = |group: &[usize]| {
        group.iter().copied().min_by(|&a, &b| {
            let (a, b) = (&candidates[a], &candidates[b]);
            same_album(b)
                .cmp(&same_album(a))
                .then(off(a).total_cmp(&off(b)))
        })
    };
    groups
        .iter()
        .max_by(|a, b| {
            a.len()
                .cmp(&b.len())
                .then(
                    a.iter()
                        .any(|&i| same_album(&candidates[i]))
                        .cmp(&b.iter().any(|&i| same_album(&candidates[i]))),
                )
                // The earlier group wins a full tie (max_by keeps the last).
                .then(std::cmp::Ordering::Greater)
        })
        .and_then(|group| best_in(group))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ttml_lines_and_words() {
        let ttml = r#"<tt><head><metadata/></head><body dur="3:20"><div><p begin="27.395" end="28.960"><span begin="27.395" end="27.549">I</span> <span begin="27.549" end="27.740">been</span> <span begin="31.839" end="31.996">e</span><span begin="31.996" end="32.529">nough</span><span ttm:role="x-bg"><span begin="28.0" end="28.5">(oh)</span></span></p><p begin="0:40.000" end="0:41.500"><span begin="0:40.000" end="0:41.500">Rock &amp; roll</span></p></div></body></tt>"#;
        let lines = parse_ttml(ttml);
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        // A gap of more than four seconds after the first line.
        assert_eq!(texts, ["I been enough", "", "Rock & roll", ""]);
        assert_eq!(lines[0].at, Duration::from_millis(27_395));
        assert_eq!(lines[0].words.len(), 3);
        assert_eq!(lines[0].words[1].at, Duration::from_millis(27_549));
        assert_eq!(lines[1].at, Duration::from_millis(28_960));
        assert_eq!(lines[2].at, Duration::from_secs(40));
        assert_eq!(clock("01:02:03.5"), Some(Duration::from_millis(3_723_500)));
        assert_eq!(clock("12.3s"), Some(Duration::from_millis(12_300)));
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn reads_timestamps_in_every_precision() {
        let lines =
            parse("[00:01]one\n[00:02.5]two\n[00:03.25]three\n[01:04.125]four\n[00:05:50]five");
        let times: Vec<_> = lines.iter().map(|l| l.at).collect();
        assert_eq!(times, [ms(1000), ms(2500), ms(3250), ms(5500), ms(64_125)]);
        assert_eq!(lines[0].text, "one");
    }

    #[test]
    fn skips_metadata_and_untimed_lines() {
        let lines = parse("[ar:Someone]\n[ti:Something]\nplain text\n[00:10.00]  sung line  ");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].at, ms(10_000));
        assert_eq!(lines[0].text, "sung line");
    }

    #[test]
    fn repeats_a_line_at_each_of_its_timestamps_and_keeps_gaps() {
        let lines = parse("[00:20.00][00:05.00]chorus\n[00:10.00]\n[00:12.00]verse");
        let texts: Vec<_> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["chorus", "", "verse", "chorus"]);
        assert!(lines[1].words.is_empty());
    }

    #[test]
    fn finds_the_current_and_next_line() {
        let lines = parse("[00:01.00]a\n[00:03.00]b\n[00:06.00]c");
        assert_eq!(index_at(&lines, ms(500)), None);
        assert_eq!(index_at(&lines, ms(1000)), Some(0));
        assert_eq!(index_at(&lines, ms(4000)), Some(1));
        assert_eq!(index_at(&lines, ms(9000)), Some(2));
        assert_eq!(next_change(&lines, ms(500)), Some(ms(1000)));
        assert_eq!(next_change(&lines, ms(4000)), Some(ms(6000)));
        assert_eq!(next_change(&lines, ms(9000)), None);
    }

    #[test]
    fn rejects_bad_timestamps() {
        assert!(parse("[00:75.00]x\n[aa:bb]y\n[1:2.x]z").is_empty());
    }

    #[test]
    fn reads_word_tags() {
        let lines = parse("[00:01.00]<00:01.00>alpha <00:01.50>beta <00:02.25>gamma\n[00:04.00]x");
        let line = &lines[0];
        assert_eq!(line.text, "alpha beta gamma");
        let words: Vec<_> = line
            .words
            .iter()
            .map(|w| (w.at, &line.text[..w.end]))
            .collect();
        assert_eq!(
            words,
            [
                (ms(1000), "alpha"),
                (ms(1500), "alpha beta"),
                (ms(2250), "alpha beta gamma")
            ]
        );
        assert_eq!(words_at(line, ms(1600)), 2);
        assert_eq!(next_change(&lines, ms(1600)), Some(ms(2250)));
    }

    #[test]
    fn estimates_words_in_order_within_the_line() {
        let lines = parse("[00:10.00]aa bbbb cc\n[00:12.00]next");
        let words = &lines[0].words;
        assert_eq!(words.len(), 3);
        assert_eq!(words[0].at, ms(10_000));
        assert!(words[0].at < words[1].at && words[1].at < words[2].at);
        assert!(words[2].at < ms(12_000));
        // The longer word takes longer.
        assert!(words[2].at - words[1].at > words[1].at - words[0].at);
        assert_eq!(&lines[0].text[..words[1].end], "aa bbbb");
        // A long pause after a short line does not stretch it.
        let lines = parse("[00:10.00]short\n[00:40.00]next");
        assert_eq!(lines[0].words.len(), 1);
        let lines = parse("[00:10.00]two words\n[00:40.00]next");
        assert!(lines[0].words[1].at < ms(11_000));
        // A slow line, sung over six seconds, is spread over them.
        let lines = parse("[00:10.00]one two three four\n[00:16.00]next");
        assert!(lines[0].words[3].at > ms(13_500));
    }

    #[test]
    fn cleans_titles_as_services_name_them() {
        assert_eq!(
            clean_title("Night Drive (Official Video)", "Some Band"),
            "Night Drive"
        );
        assert_eq!(clean_title("Night Drive [Lyrics]", ""), "Night Drive");
        assert_eq!(
            clean_title("Some Band - Night Drive (Audio)", "Some Band"),
            "Night Drive"
        );
        assert_eq!(
            clean_title("Night Drive - Remastered 2011", ""),
            "Night Drive"
        );
        assert_eq!(clean_title("Night Drive (feat. Guest)", ""), "Night Drive");
        // What belongs to the title stays.
        assert_eq!(
            clean_title("Night Drive (Part II)", ""),
            "Night Drive (Part II)"
        );
        assert_eq!(clean_title("Night Drive - Live", ""), "Night Drive - Live");
        assert_eq!(clean_title("(Official Video)", ""), "(Official Video)");
    }

    #[test]
    fn takes_the_main_artist() {
        assert_eq!(main_artist("Some Band, Guest & Other"), "Some Band");
        assert_eq!(main_artist("Some Band feat. Guest"), "Some Band");
        assert_eq!(main_artist("Some Band x Guest"), "Some Band");
        assert_eq!(main_artist("Some Band - Topic"), "Some Band");
        assert_eq!(main_artist("SomeBandVEVO"), "SomeBand");
        assert_eq!(main_artist("Ñandú"), "Ñandú");
    }

    #[test]
    fn names_a_video_by_its_title() {
        let first = |title: &str, artist: &str| names(title, artist, false)[0].clone();
        let pair = |title: &str, artist: &str| (title.to_string(), artist.to_string());
        // The band's own channel, whatever it adds to the name.
        for (title, channel) in [
            ("Some Band - Night Drive (Official Video)", "SomeBandVEVO"),
            ("Some Band – Night Drive", "Some Band Official"),
            (
                "Some Band, Guest - Night Drive | Official Video",
                "Some Band",
            ),
        ] {
            assert_eq!(first(title, channel), pair("Night Drive", "Some Band"));
        }
        // Anybody's channel: as given first, then by the title.
        assert_eq!(
            names("Some Band - Night Drive Letra", "Lyrics 4 You", false),
            [
                pair("Some Band - Night Drive Letra", "Lyrics 4 You"),
                pair("Night Drive", "Some Band")
            ]
        );
        // A music app's title is a title, and a version is not a song.
        assert_eq!(names("Night - Drive", "Some Band", true).len(), 1);
        assert_eq!(names("Night Drive - Live", "Some Band", false).len(), 1);
        assert_eq!(names("Lyrics", "Some Band", false).len(), 1);
        assert_eq!(names("", "", false).len(), 1);
    }

    #[test]
    fn tells_real_word_times_from_estimates() {
        let plain = "[00:10.00]one two\n[00:12.00]three four\n[00:14.00]five six";
        assert!(!word_timed(&parse(plain)));
        let tagged = "[00:10.00]<00:10.00>one <00:10.50>two\n\
            [00:12.00]<00:12.00>three <00:12.50>four\n[00:14.00]<00:14.00>five <00:14.50>six";
        assert!(word_timed(&parse(tagged)));
        assert!(agree(&parse(plain), &parse(tagged)));
        // The same words, timed on a recording with a longer intro.
        let later = "[00:15.00]one two\n[00:17.00]three four\n[00:19.00]five six";
        assert!(!agree(&parse(plain), &parse(later)));
        assert!(!agree(&parse(plain), &[]));
    }

    #[test]
    fn falls_back_to_the_closest_lengths() {
        let candidates = [
            candidate(233.0, "A", 1000),
            candidate(245.0, "A", 9000),
            candidate(245.5, "A", 9100),
            candidate(253.0, "A", 12_000),
        ];
        // Nothing within 3 s of 258: the 253 s version is the closest.
        assert_eq!(pick(&candidates, Some(258.0), ""), Some(3));
        // Nothing within 20 s: no lyrics.
        assert_eq!(pick(&candidates, Some(300.0), ""), None);
    }

    fn candidate(duration: f64, album: &str, first: u64) -> Candidate {
        Candidate {
            duration: Some(duration),
            album: album.into(),
            first: ms(first),
        }
    }

    #[test]
    fn picks_the_version_most_agree_on() {
        let candidates = [
            candidate(267.0, "Hits", 2040),
            candidate(269.0, "Other", 16_700),
            candidate(269.0, "Other", 16_750),
            candidate(269.0, "Album", 17_910),
            candidate(269.0, "Album (Deluxe)", 19_390),
            candidate(269.0, "Other", 19_320),
            candidate(269.0, "Other", 19_340),
            candidate(248.0, "Other", 19_300),
        ];
        let chosen = pick(&candidates, Some(269.2), "Album").map(|i| candidates[i].first);
        assert_eq!(chosen, Some(ms(19_390)));
    }

    #[test]
    fn a_version_as_long_as_the_song_beats_a_crowd_a_little_off() {
        let candidates = [
            candidate(212.0, "Other", 9000),
            candidate(212.0, "Other", 9100),
            candidate(212.0, "Other", 9200),
            candidate(210.0, "Album", 6500),
        ];
        // Spotify says 210.3 s: the 210 s version, though the others agree.
        assert_eq!(pick(&candidates, Some(210.3), ""), Some(3));
        // Without a version that close, most agreeing still wins.
        assert_eq!(pick(&candidates, Some(211.0), ""), Some(0));
    }

    #[test]
    fn album_breaks_ties_and_nothing_fits_gives_none() {
        let candidates = [
            candidate(200.0, "Other", 5000),
            candidate(200.0, "Album", 9000),
        ];
        assert_eq!(pick(&candidates, Some(200.0), "Album"), Some(1));
        assert_eq!(pick(&candidates, Some(100.0), "Album"), None);
        assert_eq!(pick(&[], None, ""), None);
    }
}
