//! The Claude Code plan quota, captured from the status-line input.
//!
//! Claude Code passes `rate_limits` to its `statusLine` command on stdin. The
//! capture keeps the two windows in `claude-quota.json` so the shell can show
//! them offline.

use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const INPUT_LIMIT: u64 = 1024 * 1024;

/// One rate-limit window: the percent used and when it resets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Percent used, rounded and clamped to 0-100.
    pub used: u8,
    /// Unix time in seconds at which the window resets.
    pub resets_at: i64,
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
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct RateLimits {
    five_hour: Option<RawWindow>,
    seven_day: Option<RawWindow>,
}

#[derive(Deserialize)]
struct RawWindow {
    used_percentage: f64,
    resets_at: f64,
}

impl RawWindow {
    fn window(&self) -> Window {
        Window {
            used: self.used_percentage.round().clamp(0.0, 100.0) as u8,
            resets_at: self.resets_at as i64,
        }
    }
}

/// Reads `rate_limits` from a status-line JSON, or `None` when it has none.
pub fn from_status_line(input: &[u8], now: i64) -> Option<Quota> {
    let limits = serde_json::from_slice::<StatusLine>(input)
        .ok()?
        .rate_limits?;
    Some(Quota {
        saved_at: now,
        five_hour: limits.five_hour.as_ref().map(RawWindow::window),
        seven_day: limits.seven_day.as_ref().map(RawWindow::window),
    })
}

impl Quota {
    /// The windows that have not reset yet, keyed `last_5h` and `week`.
    pub fn windows(&self, now: i64) -> Vec<(&'static str, Window)> {
        [("last_5h", self.five_hour), ("week", self.seven_day)]
            .into_iter()
            .filter_map(|(key, window)| Some((key, window.filter(|w| w.resets_at > now)?)))
            .collect()
    }

    /// An ASCII line such as `5h 42% | 7d 18%`, empty when no window is live.
    pub fn summary(&self, now: i64) -> String {
        self.windows(now)
            .iter()
            .map(|(key, window)| {
                let label = if *key == "last_5h" { "5h" } else { "7d" };
                format!("{label} {}%", window.used)
            })
            .collect::<Vec<_>>()
            .join(" | ")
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
    env::var_os("LOCALAPPDATA")
        .map_or_else(env::temp_dir, PathBuf::from)
        .join("Norbanner")
        .join("claude-quota.json")
}

/// Loads a snapshot, clamping the percents; `None` when missing or broken.
pub fn load(path: &Path) -> Option<Quota> {
    let mut quota: Quota = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    for window in [&mut quota.five_hour, &mut quota.seven_day]
        .into_iter()
        .flatten()
    {
        window.used = window.used.min(100);
    }
    Some(quota)
}

/// Saves a snapshot through a temporary file and a rename.
pub fn save(path: &Path, quota: &Quota) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let saved = fs::write(&temp, serde_json::to_vec(quota)?).and_then(|()| fs::rename(&temp, path));
    if saved.is_err() {
        let _ = fs::remove_file(&temp);
    }
    saved
}

/// Reads the status-line input, prints the summary or the input itself with
/// `tee`, then saves the snapshot when the input has `rate_limits`.
pub fn capture(
    mut input: impl Read,
    output: &mut impl Write,
    tee: bool,
    path: &Path,
    now: i64,
) -> io::Result<()> {
    let mut bytes = Vec::new();
    input.by_ref().take(INPUT_LIMIT).read_to_end(&mut bytes)?;
    let quota = from_status_line(&bytes, now);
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
    printed
}

/// The `statusLine` command for an executable, with forward slashes.
pub fn status_command(exe: &Path) -> String {
    let exe = exe.to_string_lossy().replace('\\', "/");
    if exe
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/:._-".contains(c))
    {
        format!("{exe} --claude-status")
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

    fn window(used: u8, resets_at: i64) -> Option<Window> {
        Some(Window { used, resets_at })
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
    fn a_status_line_without_rate_limits_gives_nothing() {
        assert_eq!(from_status_line(br#"{"model":{"id":"x"}}"#, NOW), None);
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
        Ok(())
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
    }

    #[test]
    fn durations_read_short() {
        assert_eq!(short_duration(0), "<1m");
        assert_eq!(short_duration(59), "<1m");
        assert_eq!(short_duration(-5), "<1m");
        assert_eq!(short_duration(60), "1m");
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
        assert_eq!(loaded, Some(quota));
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
        assert_eq!(loaded, Some(new));
        Ok(())
    }

    #[test]
    fn loading_a_missing_or_broken_file_gives_nothing() -> Test {
        assert_eq!(load(&temp_file("missing")), None);
        let path = temp_file("broken");
        fs::write(&path, "not json")?;
        let loaded = load(&path);
        fs::remove_file(&path)?;
        assert_eq!(loaded, None);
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
        assert_eq!(loaded.and_then(|q| q.five_hour).map(|w| w.used), Some(100));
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
        assert!(saved.is_some());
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
        assert_eq!(saved, from_status_line(FULL.as_bytes(), NOW));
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
        assert_eq!(loaded, Some(old));
        assert!(output.is_empty());
        Ok(())
    }

    #[test]
    fn input_over_one_mebibyte_is_cut() {
        let path = temp_file("big");
        let mut input = vec![b' '; 2 * 1024 * 1024];
        input.extend_from_slice(FULL.as_bytes());
        let mut output = Vec::new();
        let result = capture(&input[..], &mut output, false, &path, NOW);
        let saved = load(&path);
        let _ = fs::remove_file(&path);
        assert!(result.is_ok());
        assert_eq!(saved, None);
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
    fn the_command_quotes_only_paths_with_spaces() {
        let exe = Path::new(r"C:\Program Files\Norbanner\norbanner.exe");
        assert_eq!(
            status_command(exe),
            r#""C:/Program Files/Norbanner/norbanner.exe" --claude-status"#
        );
    }

    #[test]
    fn the_snapshot_lives_in_the_norbanner_folder() {
        assert!(default_path().ends_with(Path::new("Norbanner").join("claude-quota.json")));
    }
}
