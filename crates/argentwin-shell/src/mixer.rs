//! Each app's volume on the default speakers, as Windows' volume mixer
//! shows it: the audio sessions of the default output, one per program
//! (a browser's many processes count as one), with their level and mute.
//!
//! A worker owns a [`MixerControl`]: it caches the sessions of the last look
//! so a drag changes their levels without enumerating every session again.
//!
//! Requires COM to be initialized on the calling thread.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use windows::{
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::{
            AudioSessionStateActive, AudioSessionStateExpired, IAudioSessionControl2,
            IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
            eConsole, eRender,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
    },
    core::{Interface, PWSTR},
};

use crate::icons::{IconImage, load_icon};

/// A program playing (or ready to play) on the default speakers.
#[derive(Clone, Debug)]
pub struct AppVolume {
    /// The program's full path: what the mixer keys it by.
    pub path: String,
    /// Its name as Windows shows it (the file's description).
    pub name: String,
    /// 0–1.
    pub level: f32,
    pub muted: bool,
    /// Whether it is making sound now.
    pub active: bool,
    pub icon: Option<IconImage>,
}

/// One session: its program, its volume control and whether it plays.
struct Session {
    path: String,
    volume: ISimpleAudioVolume,
    active: bool,
}

fn process_path(pid: u32) -> Option<String> {
    // SAFETY: The buffer has the length passed; the handle is closed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        );
        let _ = CloseHandle(process);
        read.ok()?;
        Some(String::from_utf16_lossy(&buffer[..len as usize]))
    }
}

/// The default output's sessions, leaving out Windows' own sounds and the
/// ones that ended.
fn sessions() -> Vec<Session> {
    let mut out = Vec::new();
    // SAFETY: COM calls on live objects created here.
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return out;
        };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(list) = manager.GetSessionEnumerator() else {
            return out;
        };
        let count = list.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(control) = list.GetSession(i) else {
                continue;
            };
            let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            // S_OK means it is the system sounds' session.
            if control.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let state = control.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let Ok(pid) = control.GetProcessId() else {
                continue;
            };
            if pid == 0 {
                continue;
            }
            let Some(path) = process_path(pid) else {
                continue;
            };
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            out.push(Session {
                path,
                volume,
                active: state == AudioSessionStateActive,
            });
        }
    }
    out
}

/// A program's name and icon.
type Looks = (String, Option<IconImage>);

/// Names and icons already looked up, by path (they cost a file read).
fn looks(path: &str) -> (String, Option<IconImage>) {
    static CACHE: OnceLock<Mutex<HashMap<String, Looks>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache.lock().ok().and_then(|c| c.get(path).cloned()) {
        return found;
    }
    let found = (crate::names::display_name(path), load_icon(path, 64).ok());
    if let Ok(mut c) = cache.lock() {
        c.insert(path.to_string(), found.clone());
    }
    found
}

/// The programs of `sessions`, one per path, sorted by name.
fn apps_of(sessions: &[Session]) -> Vec<AppVolume> {
    let mut apps: Vec<AppVolume> = Vec::new();
    for session in sessions {
        // SAFETY: Plain queries on a live session.
        let (level, muted) = unsafe {
            (
                session.volume.GetMasterVolume().unwrap_or(1.0),
                session.volume.GetMute().is_ok_and(|m| m.as_bool()),
            )
        };
        if let Some(app) = apps
            .iter_mut()
            .find(|a| a.path.eq_ignore_ascii_case(&session.path))
        {
            app.active |= session.active;
            continue;
        }
        let (name, icon) = looks(&session.path);
        apps.push(AppVolume {
            path: session.path.clone(),
            name,
            level: level.clamp(0.0, 1.0),
            muted,
            active: session.active,
            icon,
        });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// The mixer's sessions, kept alive on one worker thread so dragging a
/// slider can change them without enumerating every audio session again.
///
/// A worker owns it: COM interfaces are used from the thread that made them.
pub struct MixerControl {
    sessions: Vec<Session>,
}

impl Default for MixerControl {
    fn default() -> Self {
        Self::new()
    }
}

impl MixerControl {
    #[must_use]
    pub fn new() -> Self {
        Self {
            sessions: Vec::new(),
        }
    }

    /// The programs with sound now, and a fresh cache of their sessions.
    #[must_use]
    pub fn apps(&mut self) -> Vec<AppVolume> {
        self.sessions = sessions();
        apps_of(&self.sessions)
    }

    /// Sets the level (0–1) of every session of `path`; above zero also
    /// unmutes it, as Windows' mixer does. Returns whether the app was found.
    pub fn set_level(&mut self, path: &str, level: f32) -> bool {
        if set_level_of(&self.sessions, path, level) {
            return true;
        }
        // The app appeared since the cache was made: look once more.
        self.sessions = sessions();
        set_level_of(&self.sessions, path, level)
    }

    /// Mutes or unmutes every session of `path`. Returns whether the app was
    /// found.
    pub fn set_mute(&mut self, path: &str, muted: bool) -> bool {
        if set_mute_of(&self.sessions, path, muted) {
            return true;
        }
        self.sessions = sessions();
        set_mute_of(&self.sessions, path, muted)
    }
}

/// Sets `level` on the sessions at `path`; returns whether any matched.
fn set_level_of(sessions: &[Session], path: &str, level: f32) -> bool {
    let level = level.clamp(0.0, 1.0);
    let mut found = false;
    for session in sessions {
        if session.path.eq_ignore_ascii_case(path) {
            found = true;
            // SAFETY: Calls on a live session; no event context.
            unsafe {
                let _ = session.volume.SetMasterVolume(level, std::ptr::null());
                if level > 0.0 {
                    let _ = session.volume.SetMute(false, std::ptr::null());
                }
            }
        }
    }
    found
}

/// Mutes or unmutes the sessions at `path`; returns whether any matched.
fn set_mute_of(sessions: &[Session], path: &str, muted: bool) -> bool {
    let mut found = false;
    for session in sessions {
        if session.path.eq_ignore_ascii_case(path) {
            found = true;
            // SAFETY: Calls on a live session; no event context.
            unsafe {
                let _ = session.volume.SetMute(muted, std::ptr::null());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    /// Prints the sessions and their levels (run with `--ignored --nocapture`).
    #[test]
    #[ignore = "needs an app with an audio session"]
    fn lists_sessions() {
        // SAFETY: COM for this test thread only.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut mixer = MixerControl::new();
        for app in mixer.apps() {
            println!(
                "{}: level={:.2} muted={} active={}",
                app.name, app.level, app.muted, app.active
            );
        }
    }
}
