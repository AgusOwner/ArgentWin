//! The Claude Code plan quota, captured from the status-line input.
//!
//! Claude Code passes `rate_limits` to its `statusLine` command on stdin. The
//! capture keeps the two windows in `claude-quota.json` so the shell can show
//! them offline.

use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const INPUT_LIMIT: u64 = 1024 * 1024;
const FILE_LIMIT: u64 = 64 * 1024;

/// One rate-limit window: the percent used and when it resets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Percent used, rounded and clamped to 0-100.
    pub used: u8,
    /// Unix time in seconds at which the window resets.
    pub resets_at: i64,
}

impl Window {
    /// The percent used, such as `27%`, and the time from `now` to the
    /// reset, such as `5d 7h`.
    pub fn texts(&self, now: i64) -> (String, String) {
        (
            format!("{}%", self.used),
            short_duration(self.resets_at.saturating_sub(now)),
        )
    }
}

/// The last quota snapshot; a window the plan does not have is absent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Quota {
    /// Unix time in seconds at which the snapshot was taken.
    pub saved_at: i64,
    /// The five-hour window.
    pub five_hour: Option<Window>,
    /// The weekly window.
    pub seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct StatusLine {
    rate_limits: Option<Value>,
}

#[derive(Deserialize)]
struct RawWindow {
    used_percentage: f64,
    resets_at: f64,
}

impl RawWindow {
    fn window(limits: &Value, key: &str) -> Option<Window> {
        let raw = Self::deserialize(limits.get(key)?).ok()?;
        Some(Window {
            used: raw.used_percentage.round().clamp(0.0, 100.0) as u8,
            resets_at: raw.resets_at as i64,
        })
    }

    fn unexpected(limits: &Value) -> bool {
        limits.as_object().is_none_or(|limits| {
            ["five_hour", "seven_day"].into_iter().any(|key| {
                limits
                    .get(key)
                    .is_some_and(|raw| !raw.is_null() && Self::deserialize(raw).is_err())
            })
        })
    }
}

fn rate_limits(input: &[u8]) -> Option<Value> {
    serde_json::from_slice::<StatusLine>(input)
        .ok()?
        .rate_limits
}

fn from_limits(limits: &Value, now: i64) -> Option<Quota> {
    let five_hour = RawWindow::window(limits, "five_hour");
    let seven_day = RawWindow::window(limits, "seven_day");
    (five_hour.is_some() || seven_day.is_some()).then_some(Quota {
        saved_at: now,
        five_hour,
        seven_day,
    })
}

/// Reads `rate_limits` from a status-line JSON, or `None` when it has no
/// readable window.
pub fn from_status_line(input: &[u8], now: i64) -> Option<Quota> {
    from_limits(&rate_limits(input)?, now)
}

impl Quota {
    /// Whether the snapshot was taken more than an hour before `now`.
    pub fn is_stale(&self, now: i64) -> bool {
        now.saturating_sub(self.saved_at) > 3600
    }

    /// The windows that have not reset yet, keyed `last_5h` and `week`.
    pub fn windows(&self, now: i64) -> Vec<(&'static str, Window)> {
        [("last_5h", self.five_hour), ("week", self.seven_day)]
            .into_iter()
            .filter_map(|(key, window)| Some((key, window.filter(|w| w.resets_at > now)?)))
            .collect()
    }

    /// The windows the Claude widget gives a row: the live ones, none once
    /// the snapshot is stale.
    pub fn rows(&self, now: i64) -> Vec<(&'static str, Window)> {
        if self.is_stale(now) {
            Vec::new()
        } else {
            self.windows(now)
        }
    }

    /// An ASCII line such as `5h 42% | 7d 18%`, empty when no window is live.
    pub fn summary(&self, now: i64) -> String {
        self.windows(now)
            .iter()
            .map(|(key, window)| format!("{} {}%", short_name(key), window.used))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// What the bar's item shows for each row: the window's short name
    /// (`5h`, `7d`), the percent used and the used fraction.
    pub fn bar_rows(&self, now: i64) -> Vec<(&'static str, String, f32)> {
        self.rows(now)
            .into_iter()
            .map(|(key, window)| {
                let window = Window {
                    used: window.used.min(100),
                    ..window
                };
                (
                    short_name(key),
                    window.texts(now).0,
                    f32::from(window.used) / 100.0,
                )
            })
            .collect()
    }
}

fn short_name(key: &str) -> &'static str {
    match key {
        "last_5h" => "5h",
        "week" => "7d",
        _ => "?",
    }
}

/// A short span such as `<1m`, `2h 14m` or `3d 4h`.
pub fn short_duration(secs: i64) -> String {
    let (days, hours, minutes) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        "<1m".into()
    }
}

/// Where the snapshot lives, `claude-quota.json` in the data folder.
pub fn default_path() -> PathBuf {
    path_in(env::var_os("LOCALAPPDATA"))
}

fn path_in(data: Option<OsString>) -> PathBuf {
    data.map_or_else(env::temp_dir, PathBuf::from)
        .join("Norbanner")
        .join("claude-quota.json")
}

/// Loads a snapshot, clamping the percents; `Ok(None)` when there is no file.
pub fn load(path: &Path) -> io::Result<Option<Quota>> {
    let file = match fs::File::open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let mut bytes = Vec::new();
    file.take(FILE_LIMIT).read_to_end(&mut bytes)?;
    let mut quota: Quota = serde_json::from_slice(&bytes)?;
    for window in [&mut quota.five_hour, &mut quota.seven_day]
        .into_iter()
        .flatten()
    {
        window.used = window.used.min(100);
    }
    Ok(Some(quota))
}

/// Saves a snapshot through a temporary file and a rename.
pub fn save(path: &Path, quota: &Quota) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let json = serde_json::to_vec(quota)?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let _ = fs::remove_file(&temp);
    let saved = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut file| file.write_all(&json))
        .and_then(|()| fs::rename(&temp, path));
    if saved.is_err() {
        let _ = fs::remove_file(&temp);
    }
    saved
}

/// Reads the status-line input, prints the summary or the input itself with
/// `tee`, then saves the snapshot when `rate_limits` has a readable window.
/// `rate_limits` without windows keeps the old snapshot; one that is not an
/// object or has a window that cannot be read is an `InvalidData` error.
pub fn capture(
    mut input: impl Read,
    output: &mut impl Write,
    tee: bool,
    path: &Path,
    now: i64,
) -> io::Result<()> {
    let mut bytes = Vec::new();
    if let Err(error) = input.by_ref().take(INPUT_LIMIT).read_to_end(&mut bytes) {
        if tee {
            let _ = output.write_all(&bytes).and_then(|()| output.flush());
        }
        return Err(error);
    }
    let limits = rate_limits(&bytes);
    let quota = limits.as_ref().and_then(|limits| from_limits(limits, now));
    let printed = if tee {
        output
            .write_all(&bytes)
            .and_then(|()| io::copy(&mut input, output).map(drop))
    } else {
        match quota.as_ref().map(|quota| quota.summary(now)) {
            Some(line) if !line.is_empty() => writeln!(output, "{line}"),
            _ => Ok(()),
        }
    }
    .and_then(|()| output.flush());
    if let Some(quota) = quota {
        save(path, &quota)?;
    }
    if limits.as_ref().is_some_and(RawWindow::unexpected) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "rate_limits is not an object or has a window that cannot be read",
        ));
    }
    printed
}

/// The `statusLine` command for an executable, with forward slashes, in
/// single quotes when the shell would expand the path.
pub fn status_command(exe: &Path) -> String {
    let exe = exe.to_string_lossy().replace('\\', "/");
    if exe
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/:._-".contains(c))
    {
        format!("{exe} --claude-status")
    } else if exe.contains(['$', '`', '"']) {
        format!("'{}' --claude-status", exe.replace('\'', r"'\''"))
    } else {
        format!("\"{exe}\" --claude-status")
    }
}

#[cfg(test)]
mod tests {
    use std::{error::Error, fs};

    use super::*;

    type Test = Result<(), Box<dyn Error>>;

    const NOW: i64 = 1_000_000;

    const FULL: &str = r#"{"model":{"id":"x"},"rate_limits":{
        "five_hour":{"used_percentage":41.6,"resets_at":1008400},
        "seven_day":{"used_percentage":18,"resets_at":1259200}}}"#;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "norbanner-quota-{}-{name}.json",
            std::process::id()
        ))
    }

    fn temp_folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("norbanner-quota-{}-{name}", std::process::id()))
    }

    fn names(folder: &Path) -> io::Result<Vec<String>> {
        fs::read_dir(folder)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    fn window(used: u8, resets_at: i64) -> Option<Window> {
        Some(Window { used, resets_at })
    }

    fn week(used_percentage: &str, resets_at: &str) -> Option<Window> {
        let json = format!(
            r#"{{"rate_limits":{{"seven_day":{{"used_percentage":{used_percentage},"resets_at":{resets_at}}}}}}}"#
        );
        from_status_line(json.as_bytes(), NOW)?.seven_day
    }

    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("broken"))
        }
    }

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_full_status_line_gives_both_windows() -> Test {
        let quota = from_status_line(FULL.as_bytes(), NOW).ok_or("no quota")?;
        assert_eq!(quota.saved_at, NOW);
        assert_eq!(quota.five_hour, window(42, 1_008_400));
        assert_eq!(quota.seven_day, window(18, 1_259_200));
        Ok(())
    }

    #[test]
    fn a_plan_without_the_five_hour_window_gives_only_the_week() -> Test {
        let json = r#"{"rate_limits":{"seven_day":{"used_percentage":7,"resets_at":1259200}}}"#;
        let quota = from_status_line(json.as_bytes(), NOW).ok_or("no quota")?;
        assert_eq!(quota.five_hour, None);
        assert_eq!(quota.seven_day, window(7, 1_259_200));
        Ok(())
    }

    #[test]
    fn a_bad_window_is_dropped_and_the_other_is_kept() -> Test {
        for five_hour in [
            "null",
            r#""5h""#,
            r#"{"used_percentage":"42","resets_at":1008400}"#,
            r#"{"used_percentage":null,"resets_at":1008400}"#,
            r#"{"used_percentage":42}"#,
            r#"{"resets_at":1008400}"#,
        ] {
            let json = format!(
                r#"{{"rate_limits":{{"five_hour":{five_hour},"seven_day":{{"used_percentage":18,"resets_at":1259200}}}}}}"#
            );
            let quota = from_status_line(json.as_bytes(), NOW).ok_or(five_hour)?;
            assert_eq!(quota.five_hour, None, "{five_hour}");
            assert_eq!(quota.seven_day, window(18, 1_259_200), "{five_hour}");
        }
        Ok(())
    }

    #[test]
    fn rate_limits_without_a_usable_window_give_nothing() {
        for limits in [
            "{}",
            r#"{"five_hour":null,"seven_day":null}"#,
            r#"{"seven_day":{"used_percentage":"42","resets_at":1259200}}"#,
            r#""limits""#,
        ] {
            let json = format!(r#"{{"rate_limits":{limits}}}"#);
            assert_eq!(from_status_line(json.as_bytes(), NOW), None, "{limits}");
        }
    }

    #[test]
    fn a_status_line_without_rate_limits_gives_nothing() {
        assert_eq!(from_status_line(br#"{"model":{"id":"x"}}"#, NOW), None);
        assert_eq!(from_status_line(br#"{"rate_limits":null}"#, NOW), None);
    }

    #[test]
    fn broken_json_gives_nothing() {
        assert_eq!(from_status_line(b"{\"rate_limits\": {", NOW), None);
        assert_eq!(from_status_line(b"", NOW), None);
        assert_eq!(from_status_line(&[0xff, 0xfe, 0x00], NOW), None);
    }

    #[test]
    fn percentages_round_and_clamp() -> Test {
        let json = r#"{"rate_limits":{
            "five_hour":{"used_percentage":104.7,"resets_at":1008400},
            "seven_day":{"used_percentage":-1,"resets_at":1259200}}}"#;
        let quota = from_status_line(json.as_bytes(), NOW).ok_or("no quota")?;
        assert_eq!(quota.five_hour.map(|w| w.used), Some(100));
        assert_eq!(quota.seven_day.map(|w| w.used), Some(0));
        let rounded = FULL.replace("18,", "41.6,");
        let quota = from_status_line(rounded.as_bytes(), NOW).ok_or("no quota")?;
        assert_eq!(quota.seven_day.map(|w| w.used), Some(42));
        assert_eq!(week("0.5", "1259200").map(|w| w.used), Some(1));
        assert_eq!(week("99.5", "1259200").map(|w| w.used), Some(100));
        Ok(())
    }

    #[test]
    fn reset_times_drop_their_fraction_and_saturate() {
        assert_eq!(week("1", "1008400.9"), window(1, 1_008_400));
        assert_eq!(week("1", "1e30"), window(1, i64::MAX));
        let negative = Quota {
            seven_day: week("1", "-5"),
            ..Quota::default()
        };
        assert!(negative.seven_day.is_some());
        assert_eq!(negative.windows(NOW), Vec::new());
    }

    #[test]
    fn expired_windows_are_hidden() {
        let quota = Quota {
            saved_at: NOW - 100,
            five_hour: window(90, NOW - 1),
            seven_day: window(10, NOW + 60),
        };
        assert_eq!(
            quota.windows(NOW),
            vec![(
                "week",
                Window {
                    used: 10,
                    resets_at: NOW + 60
                }
            )]
        );
        assert_eq!(quota.windows(NOW + 60), Vec::new());
    }

    #[test]
    fn live_windows_come_in_order_with_their_keys() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        let keys: Vec<_> = quota.windows(NOW).into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["last_5h", "week"]);
    }

    #[test]
    fn the_summary_names_both_live_windows() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        assert_eq!(quota.summary(NOW), "5h 42% | 7d 18%");
    }

    #[test]
    fn the_summary_names_only_the_live_windows() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW - 1),
            seven_day: window(18, NOW + 20),
        };
        assert_eq!(quota.summary(NOW), "7d 18%");
        assert_eq!(Quota::default().summary(NOW), "");
        let five_hour = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: None,
        };
        assert_eq!(five_hour.summary(NOW), "5h 42%");
    }

    #[test]
    fn the_bar_names_each_window_with_its_percent_the_five_hours_first() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        assert_eq!(
            quota.bar_rows(NOW),
            vec![
                ("5h", "42%".to_string(), 0.42),
                ("7d", "18%".to_string(), 0.18)
            ]
        );
    }

    #[test]
    fn a_plan_with_only_the_week_gets_one_bar_row() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: None,
            seven_day: window(27, NOW + 20),
        };
        assert_eq!(quota.bar_rows(NOW), vec![("7d", "27%".to_string(), 0.27)]);
        let full = Quota {
            seven_day: window(100, NOW + 20),
            ..quota
        };
        assert_eq!(full.bar_rows(NOW), vec![("7d", "100%".to_string(), 1.0)]);
    }

    #[test]
    fn a_bar_row_never_goes_past_a_full_window() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(250, NOW + 10),
            seven_day: None,
        };
        assert_eq!(quota.bar_rows(NOW), vec![("5h", "100%".to_string(), 1.0)]);
    }

    #[test]
    fn only_the_two_known_windows_get_a_short_name() {
        assert_eq!(short_name("last_5h"), "5h");
        assert_eq!(short_name("week"), "7d");
        assert_eq!(short_name("other"), "?");
    }

    #[test]
    fn the_bar_has_no_rows_without_a_live_window_or_once_the_snapshot_is_stale() {
        assert_eq!(Quota::default().bar_rows(NOW), Vec::new());
        let quota = Quota {
            saved_at: NOW - 100,
            five_hour: window(90, NOW - 1),
            seven_day: window(0, NOW + 60),
        };
        assert_eq!(quota.bar_rows(NOW), vec![("7d", "0%".to_string(), 0.0)]);
        assert_eq!(quota.bar_rows(NOW + 60), Vec::new());
        let stale = Quota {
            saved_at: NOW - 3601,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        assert_eq!(stale.bar_rows(NOW), Vec::new());
    }

    #[test]
    fn durations_read_short() {
        assert_eq!(short_duration(0), "<1m");
        assert_eq!(short_duration(59), "<1m");
        assert_eq!(short_duration(-5), "<1m");
        assert_eq!(short_duration(60), "1m");
        assert_eq!(short_duration(3599), "59m");
        assert_eq!(short_duration(3600), "1h 0m");
        assert_eq!(short_duration(86_399), "23h 59m");
        assert_eq!(short_duration(86_400), "1d 0h");
        assert_eq!(short_duration(2 * 3600 + 14 * 60 + 30), "2h 14m");
        assert_eq!(short_duration(3 * 86400 + 4 * 3600 + 59 * 60), "3d 4h");
    }

    #[test]
    fn a_saved_quota_loads_back_the_same() -> Test {
        let path = temp_file("round-trip");
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: None,
        };
        save(&path, &quota)?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(loaded?, Some(quota));
        Ok(())
    }

    #[test]
    fn saving_replaces_the_old_file() -> Test {
        let path = temp_file("replace");
        let old = Quota {
            saved_at: 1,
            five_hour: window(1, 2),
            seven_day: window(3, 4),
        };
        let new = Quota {
            saved_at: 5,
            five_hour: None,
            seven_day: window(6, 7),
        };
        save(&path, &old)?;
        save(&path, &new)?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(loaded?, Some(new));
        Ok(())
    }

    #[test]
    fn saving_creates_missing_folders_and_leaves_no_temporary_file() -> Test {
        let folder = temp_folder("nested");
        let path = folder.join("Norbanner").join("claude-quota.json");
        save(&path, &Quota::default())?;
        let names = names(&folder.join("Norbanner"));
        fs::remove_dir_all(&folder)?;
        assert_eq!(names?, ["claude-quota.json"]);
        Ok(())
    }

    #[test]
    fn saving_replaces_a_stale_temporary_file() -> Test {
        let folder = temp_folder("stale");
        let path = folder.join("claude-quota.json");
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join(format!("claude-quota.json.{}.tmp", std::process::id())),
            "stale",
        )?;
        let saved = save(&path, &Quota::default());
        let names = names(&folder);
        fs::remove_dir_all(&folder)?;
        saved?;
        assert_eq!(names?, ["claude-quota.json"]);
        Ok(())
    }

    #[test]
    fn saving_over_a_folder_fails_and_leaves_no_temporary_file() -> Test {
        let folder = temp_folder("over-folder");
        let path = folder.join("claude-quota.json");
        fs::create_dir_all(&path)?;
        let saved = save(&path, &Quota::default());
        let names = names(&folder);
        fs::remove_dir_all(&folder)?;
        assert!(saved.is_err());
        assert_eq!(names?, ["claude-quota.json"]);
        Ok(())
    }

    #[test]
    fn a_missing_file_loads_as_nothing_and_a_broken_one_as_an_error() -> Test {
        assert_eq!(load(&temp_file("missing"))?, None);
        let path = temp_file("broken");
        fs::write(&path, "not json")?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert!(loaded.is_err());
        Ok(())
    }

    #[test]
    fn a_file_over_64_kib_is_not_read_whole() -> Test {
        let path = temp_file("huge");
        fs::write(&path, " ".repeat(64 * 1024) + r#"{"savedAt":1}"#)?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert!(loaded.is_err());
        Ok(())
    }

    #[test]
    fn loading_clamps_percentages_that_are_too_big() -> Test {
        let path = temp_file("clamp");
        fs::write(
            &path,
            r#"{"savedAt":1,"fiveHour":{"used":250,"resetsAt":2}}"#,
        )?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(loaded?.and_then(|q| q.five_hour).map(|w| w.used), Some(100));
        Ok(())
    }

    #[test]
    fn capture_with_tee_passes_the_input_through_unchanged() -> Test {
        let path = temp_file("tee");
        let mut output = Vec::new();
        capture(FULL.as_bytes(), &mut output, true, &path, NOW)?;
        let saved = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(output, FULL.as_bytes());
        assert!(saved?.is_some());
        Ok(())
    }

    #[test]
    fn capture_prints_the_summary_and_saves() -> Test {
        let path = temp_file("print");
        let mut output = Vec::new();
        capture(FULL.as_bytes(), &mut output, false, &path, NOW)?;
        let saved = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(String::from_utf8(output)?, "5h 42% | 7d 18%\n");
        assert_eq!(saved?, from_status_line(FULL.as_bytes(), NOW));
        Ok(())
    }

    #[test]
    fn capture_keeps_the_old_snapshot_when_rate_limits_is_missing() -> Test {
        let path = temp_file("keep");
        let old = Quota {
            saved_at: 1,
            five_hour: window(5, NOW + 10),
            seven_day: None,
        };
        save(&path, &old)?;
        let mut output = Vec::new();
        capture(
            &br#"{"model":{"id":"x"}}"#[..],
            &mut output,
            false,
            &path,
            NOW,
        )?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(loaded?, Some(old));
        assert!(output.is_empty());
        Ok(())
    }

    const OLD: Quota = Quota {
        saved_at: 1,
        five_hour: Some(Window {
            used: 5,
            resets_at: NOW + 10,
        }),
        seven_day: None,
    };

    type Captured = (Result<(), io::ErrorKind>, Vec<u8>, Option<Quota>);

    fn capture_over_old(name: &str, limits: &str, tee: bool) -> Result<Captured, Box<dyn Error>> {
        let path = temp_file(name);
        save(&path, &OLD)?;
        let input = format!(r#"{{"rate_limits":{limits}}}"#);
        let mut output = Vec::new();
        let result = capture(input.as_bytes(), &mut output, tee, &path, NOW);
        let loaded = load(&path);
        fs::remove_file(&path)?;
        Ok((result.map_err(|error| error.kind()), output, loaded?))
    }

    #[test]
    fn capture_takes_rate_limits_without_windows_as_nothing_to_save() -> Test {
        for limits in [
            "{}",
            r#"{"five_hour":null,"seven_day":null}"#,
            r#"{"five_hour":null}"#,
            r#"{"other":{"used_percentage":1,"resets_at":2}}"#,
        ] {
            let input = format!(r#"{{"rate_limits":{limits}}}"#);
            let (result, output, saved) = capture_over_old("no-windows-tee", limits, true)?;
            assert_eq!(result, Ok(()), "{limits}");
            assert_eq!(output, input.as_bytes(), "{limits}");
            assert_eq!(saved, Some(OLD), "{limits}");
            let (result, output, saved) = capture_over_old("no-windows", limits, false)?;
            assert_eq!(result, Ok(()), "{limits}");
            assert!(output.is_empty(), "{limits}");
            assert_eq!(saved, Some(OLD), "{limits}");
        }
        Ok(())
    }

    #[test]
    fn capture_reports_rate_limits_that_are_not_an_object_and_keeps_the_old_snapshot() -> Test {
        for limits in [r#""limits""#, "5", "[]", "true"] {
            let input = format!(r#"{{"rate_limits":{limits}}}"#);
            let (result, output, saved) = capture_over_old("not-an-object", limits, true)?;
            assert_eq!(result, Err(io::ErrorKind::InvalidData), "{limits}");
            assert_eq!(output, input.as_bytes(), "{limits}");
            assert_eq!(saved, Some(OLD), "{limits}");
        }
        Ok(())
    }

    #[test]
    fn capture_reports_a_window_it_cannot_read_and_keeps_the_old_snapshot() -> Test {
        for limits in [
            r#"{"five_hour":"5h"}"#,
            r#"{"five_hour":[]}"#,
            r#"{"five_hour":{"used_percentage":"42","resets_at":1008400}}"#,
            r#"{"five_hour":{"used_percentage":null,"resets_at":1008400}}"#,
            r#"{"five_hour":{"used_percentage":42}}"#,
            r#"{"seven_day":{"resets_at":1259200},"five_hour":null}"#,
        ] {
            let input = format!(r#"{{"rate_limits":{limits}}}"#);
            let (result, output, saved) = capture_over_old("bad-window", limits, true)?;
            assert_eq!(result, Err(io::ErrorKind::InvalidData), "{limits}");
            assert_eq!(output, input.as_bytes(), "{limits}");
            assert_eq!(saved, Some(OLD), "{limits}");
        }
        Ok(())
    }

    #[test]
    fn capture_saves_the_readable_window_and_reports_the_other() -> Test {
        let limits = r#"{"five_hour":{"used_percentage":"42","resets_at":1008400},
            "seven_day":{"used_percentage":18,"resets_at":1259200}}"#;
        let (result, output, saved) = capture_over_old("one-bad-window", limits, false)?;
        assert_eq!(result, Err(io::ErrorKind::InvalidData));
        assert_eq!(String::from_utf8(output)?, "7d 18%\n");
        assert_eq!(
            saved,
            Some(Quota {
                saved_at: NOW,
                five_hour: None,
                seven_day: window(18, 1_259_200),
            })
        );
        Ok(())
    }

    #[test]
    fn capture_saves_windows_that_already_reset_but_prints_nothing() -> Test {
        let path = temp_file("expired");
        let input = r#"{"rate_limits":{
            "five_hour":{"used_percentage":50,"resets_at":999000},
            "seven_day":{"used_percentage":20,"resets_at":1000000}}}"#;
        let mut output = Vec::new();
        capture(input.as_bytes(), &mut output, false, &path, NOW)?;
        let saved = load(&path)?.ok_or("not saved")?;
        fs::remove_file(&path)?;
        assert!(output.is_empty());
        assert_eq!(saved.five_hour, window(50, 999_000));
        assert_eq!(saved.seven_day, window(20, NOW));
        assert_eq!(saved.summary(NOW), "");
        Ok(())
    }

    #[test]
    fn capture_with_tee_passes_on_what_it_read_before_the_input_broke() -> Test {
        let path = temp_file("broken-input");
        let mut output = Vec::new();
        let result = capture(FULL.as_bytes().chain(Broken), &mut output, true, &path, NOW);
        let saved = load(&path);
        let _ = fs::remove_file(&path);
        assert!(result.is_err());
        assert_eq!(output, FULL.as_bytes());
        assert_eq!(saved?, None);
        Ok(())
    }

    #[test]
    fn capture_with_tee_still_saves_when_the_output_is_broken() -> Test {
        let path = temp_file("broken-output");
        let result = capture(FULL.as_bytes(), &mut Broken, true, &path, NOW);
        let saved = load(&path);
        fs::remove_file(&path)?;
        assert!(result.is_err());
        assert_eq!(saved?, from_status_line(FULL.as_bytes(), NOW));
        Ok(())
    }

    #[test]
    fn capture_with_tee_passes_a_big_input_through_whole() -> Test {
        let path = temp_file("big-tee");
        let mut input = vec![b' '; 5 * 512 * 1024];
        input.extend_from_slice(FULL.as_bytes());
        let mut output = Vec::new();
        capture(&input[..], &mut output, true, &path, NOW)?;
        let saved = load(&path);
        let _ = fs::remove_file(&path);
        assert!(output == input);
        assert_eq!(saved?, None);
        Ok(())
    }

    #[test]
    fn input_over_one_mebibyte_is_cut() -> Test {
        let path = temp_file("big");
        let mut input = vec![b' '; 2 * 1024 * 1024];
        input.extend_from_slice(FULL.as_bytes());
        let mut output = Vec::new();
        let result = capture(&input[..], &mut output, false, &path, NOW);
        let saved = load(&path);
        let _ = fs::remove_file(&path);
        assert!(result.is_ok());
        assert_eq!(saved?, None);
        Ok(())
    }

    #[test]
    fn the_command_uses_forward_slashes() {
        let exe = Path::new(r"C:\Tools\norbanner.exe");
        assert_eq!(
            status_command(exe),
            "C:/Tools/norbanner.exe --claude-status"
        );
    }

    #[test]
    fn the_command_double_quotes_paths_with_spaces() {
        let exe = Path::new(r"C:\Program Files\Norbanner\norbanner.exe");
        assert_eq!(
            status_command(exe),
            r#""C:/Program Files/Norbanner/norbanner.exe" --claude-status"#
        );
    }

    #[test]
    fn the_command_single_quotes_paths_the_shell_would_expand() {
        assert_eq!(
            status_command(Path::new(r"C:\Users\a$b\it's\norbanner.exe")),
            r"'C:/Users/a$b/it'\''s/norbanner.exe' --claude-status"
        );
        assert_eq!(
            status_command(Path::new("/opt/a`b/norbanner")),
            "'/opt/a`b/norbanner' --claude-status"
        );
        assert_eq!(
            status_command(Path::new(r#"/opt/a"b/norbanner"#)),
            r#"'/opt/a"b/norbanner' --claude-status"#
        );
    }

    #[test]
    fn the_snapshot_lives_in_the_norbanner_folder() {
        assert!(default_path().ends_with(Path::new("Norbanner").join("claude-quota.json")));
    }

    #[test]
    fn the_snapshot_lives_in_the_data_folder_or_else_the_temp_folder() {
        let data = std::env::temp_dir().join("data");
        assert_eq!(
            path_in(Some(data.clone().into_os_string())),
            data.join("Norbanner").join("claude-quota.json")
        );
        assert_eq!(
            path_in(None),
            std::env::temp_dir()
                .join("Norbanner")
                .join("claude-quota.json")
        );
    }

    #[test]
    fn a_snapshot_goes_stale_after_an_hour() {
        let saved = |saved_at| Quota {
            saved_at,
            ..Quota::default()
        };
        assert!(!saved(NOW - 3600).is_stale(NOW));
        assert!(saved(NOW - 3601).is_stale(NOW));
        assert!(!saved(NOW + 60).is_stale(NOW));
        assert!(saved(i64::MIN).is_stale(NOW));
        assert!(!saved(i64::MAX).is_stale(i64::MIN));
    }

    #[test]
    fn a_plan_with_only_the_week_gets_one_row() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: None,
            seven_day: window(27, NOW + 20),
        };
        assert_eq!(
            quota.rows(NOW),
            vec![(
                "week",
                Window {
                    used: 27,
                    resets_at: NOW + 20
                }
            )]
        );
    }

    #[test]
    fn both_windows_get_a_row_the_five_hours_first() {
        let quota = Quota {
            saved_at: NOW,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        let keys: Vec<_> = quota.rows(NOW).into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["last_5h", "week"]);
    }

    #[test]
    fn no_rows_without_a_live_window_or_once_the_snapshot_is_stale() {
        assert_eq!(Quota::default().rows(NOW), Vec::new());
        let expired = Quota {
            saved_at: NOW,
            five_hour: window(90, NOW - 1),
            seven_day: window(10, NOW),
        };
        assert_eq!(expired.rows(NOW), Vec::new());
        let old = Quota {
            saved_at: NOW - 3601,
            five_hour: window(42, NOW + 10),
            seven_day: window(18, NOW + 20),
        };
        assert_eq!(old.rows(NOW), Vec::new());
        assert_eq!(old.rows(NOW - 1).len(), 2);
    }

    #[test]
    fn a_row_reads_the_percent_used_and_the_time_to_the_reset() {
        let week = Window {
            used: 27,
            resets_at: NOW + 5 * 86_400 + 7 * 3600 + 59 * 60,
        };
        assert_eq!(week.texts(NOW), ("27%".to_string(), "5d 7h".to_string()));
        let full = Window {
            used: 100,
            resets_at: NOW + 30,
        };
        assert_eq!(full.texts(NOW), ("100%".to_string(), "<1m".to_string()));
    }
}
