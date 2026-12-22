//! Global shortcuts.
//!
//! Tapping the Windows key on its own toggles the launcher, as tapping
//! Super does on Caelestia. A low-level keyboard hook sees the key go down
//! and up with nothing in between; it then holds the release back and sends
//! an unassigned key and only then the release, so Explorer sees "Windows +
//! something" and does not open Start. Sent after the real release, the
//! unassigned key came too late in some apps: Start showed for a moment.
//! Every other Windows shortcut keeps working.
//!
//! Other shortcuts (`alt+space`, `ctrl+alt+end` …) use `RegisterHotKey`.
//!
//! Windows' own taskbar stays hidden while ArgentWin runs, but it can still
//! end up with the keyboard focus (after a click on the desktop, Win+D, or
//! when the window in front closes), with its Start button selected: Enter
//! or Space then "pressed" that button and opened Start. Those two keys are
//! kept from the hidden taskbar.
//!
//! Win+1 … Win+9 open the bar's apps, as Windows' taskbar would if it
//! showed; Ctrl+Win+digit goes to a workspace.
//!
//! Win+Space goes to the shell while it shows the keyboard language, for its
//! own switcher to answer instead of Windows'.
//!
//! While ArgentWin's sliders are on, the volume keys go to the shell, not
//! to Windows: Windows would show its own indicator for a frame or two
//! before the shell could hide it.

use std::{
    env,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS,
            KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY,
            VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_LEFT, VK_LWIN, VK_MENU, VK_NUMLOCK, VK_RETURN,
            VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE,
            VK_VOLUME_UP,
        },
        WindowsAndMessaging::{
            CallNextHookEx, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW,
            HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

use crate::events::{self, Event};

/// An unassigned virtual key that masks the Windows key's release.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

static SUPER_TAP: AtomicBool = AtomicBool::new(false);
/// Star Play waits for PLAY: Enter and Space press it.
static STAR_PLAY: AtomicBool = AtomicBool::new(false);

/// Whether Enter and Space press Star Play's PLAY.
pub fn set_star_play(waiting: bool) {
    STAR_PLAY.store(waiting, Ordering::Relaxed);
}
/// The volume keys change the volume through the shell (see the top).
static VOLUME_KEYS: AtomicBool = AtomicBool::new(false);
/// Win+Space changes the keyboard language through the shell.
static LANGUAGE_KEY: AtomicBool = AtomicBool::new(false);
/// See [`set_numbers_shown`].
static NUMBERS_SHOWN: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static TRACE_ARROW_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_ALONE: AtomicBool = AtomicBool::new(false);
/// Workspace (1-based) asked for with Ctrl+Win+digit, switched to once Windows
/// key is released (switching sends Ctrl+Win+arrows, which must not mix
/// with the Win key still held). 0 = none.
static PENDING_WORKSPACE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The digit key whose release must be swallowed too.
static SWALLOWED: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

pub const HOTKEY_LAUNCHER: i32 = 1;
pub const HOTKEY_SESSION: i32 = 2;
/// Shortcuts of launcher commands have ids from here on, in the order they
/// were given to [`Hooks::configure`].
pub const HOTKEY_COMMANDS: i32 = 100;

/// Whether the shell takes the volume keys from Windows.
pub fn set_volume_keys(enabled: bool) {
    VOLUME_KEYS.store(enabled, Ordering::Relaxed);
}

/// Whether the shell answers Win+Space instead of Windows.
pub fn set_language_key(enabled: bool) {
    LANGUAGE_KEY.store(enabled, Ordering::Relaxed);
}

/// See [`set_language_key`].
pub fn language_key() -> bool {
    LANGUAGE_KEY.load(Ordering::Relaxed)
}

/// Whether the Windows key alone opens the shell's launcher.
pub fn super_opens_launcher() -> bool {
    SUPER_TAP.load(Ordering::Relaxed)
}

/// The bar's apps show their numbers: the Windows key was held to see them,
/// so letting go of it opens nothing.
pub fn set_numbers_shown(shown: bool) {
    NUMBERS_SHOWN.store(shown, Ordering::Relaxed);
}

/// Whether a Windows key is down: its real state, not what the hook
/// remembers, as it can miss a release.
pub fn win_held() -> bool {
    // SAFETY: Reads key states.
    [VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// The volume step a key asks for: +1, −1, or 0 for mute.
fn volume_key(vk: VIRTUAL_KEY) -> Option<i32> {
    match vk {
        VK_VOLUME_UP => Some(1),
        VK_VOLUME_DOWN => Some(-1),
        VK_VOLUME_MUTE => Some(0),
        _ => None,
    }
}

pub struct Hooks {
    hook: Option<HHOOK>,
    hwnd: HWND,
    registered: Vec<i32>,
}

fn send_mask() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: MASK_KEY,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: The array lives for the duration of the call.
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// Ends a Windows key press without opening Start: the unassigned key, then
/// the release (`vk`, `scan`) held back from Explorer, in that order.
/// `false` when that cannot be done and the real release must go on: input
/// sent to a program running as administrator is dropped (UIPI), and the
/// Windows key would stay down.
fn release_masked(vk: VIRTUAL_KEY, scan: u32) -> bool {
    static ELEVATED: OnceLock<bool> = OnceLock::new();
    let elevated = *ELEVATED
        .get_or_init(|| argentwin_shell::launcher::process_is_elevated(std::process::id()));
    if !elevated && argentwin_shell::launcher::foreground_is_elevated() {
        send_mask();
        return false;
    }
    let key = |vk: VIRTUAL_KEY, scan: u32, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(MASK_KEY, 0, KEYBD_EVENT_FLAGS(0)),
        key(MASK_KEY, 0, KEYEVENTF_KEYUP),
        key(vk, scan, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    // SAFETY: The array lives for the duration of the call.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent == inputs.len() as u32
}

/// Whether the window in front is Windows' (hidden) taskbar.
fn taskbar_in_front() -> bool {
    let mut name = [0u16; 32];
    // SAFETY: Read-only queries into a bounded local buffer.
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..len]);
    name == "Shell_TrayWnd" || name == "Shell_SecondaryTrayWnd"
}

fn key_trace_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| env::var("ARGENTWIN_KEY_TRACE").is_ok_and(|value| value == "1"))
}

fn is_trace_key(vk: u16) -> bool {
    matches!(vk, 0x5B | 0x5C | 0x25..=0x28 | 0x10..=0x12 | 0xA0..=0xA5)
}

/// Captures the foreground window and its monitor work area. Called only
/// when key tracing is explicitly enabled.
fn foreground_snapshot() -> String {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return "foreground=none".to_string();
    }

    let mut class = [0u16; 128];
    let class_len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    let mut title = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title) }.max(0) as usize;
    let mut rect = RECT::default();
    let rect_text = if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        format!("{},{},{},{}", rect.left, rect.top, rect.right, rect.bottom)
    } else {
        "unavailable".to_string()
    };

    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let work_text = if monitor.is_invalid() {
        "unavailable".to_string()
    } else {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            format!(
                "{},{},{},{}",
                info.rcWork.left, info.rcWork.top, info.rcWork.right, info.rcWork.bottom
            )
        } else {
            "unavailable".to_string()
        }
    };

    format!(
        "hwnd={} class={:?} title={:?} rect={} work={}",
        hwnd.0 as isize,
        String::from_utf16_lossy(&class[..class_len]),
        String::from_utf16_lossy(&title[..title_len]),
        rect_text,
        work_text
    )
}

/// Tracing wraps the real callback so timing and decisions include every
/// early-return path without changing the hook's input handling.
unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !key_trace_enabled() {
        // SAFETY: Tracing is disabled; use the original callback directly.
        return unsafe { keyboard_inner(code, wparam, lparam).0 };
    }
    let started = std::time::Instant::now();
    let trace = if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let vk = info.vkCode as u16;
        is_trace_key(vk).then(|| {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            let win_before = WIN_DOWN.load(Ordering::Relaxed);
            let async_key = unsafe { GetAsyncKeyState(i32::from(vk)) };
            let async_left = unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) };
            let async_right = unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) };
            let arrow_with_win =
                matches!(vk, 0x25..=0x28) && (win_before || async_left < 0 || async_right < 0);
            let snapshot = if matches!(vk, 0x25..=0x28) && up {
                TRACE_ARROW_DOWN.store(false, Ordering::Relaxed);
                None
            } else if arrow_with_win && down && !TRACE_ARROW_DOWN.swap(true, Ordering::Relaxed) {
                Some(foreground_snapshot())
            } else {
                None
            };
            (
                vk,
                info.flags.0,
                down,
                up,
                win_before,
                async_key,
                async_left,
                async_right,
                snapshot,
            )
        })
    } else {
        None
    };

    // SAFETY: The original callback owns the hook event and handles all
    // existing shortcut behavior unchanged.
    let (result, swallowed) = unsafe { keyboard_inner(code, wparam, lparam) };

    if let Some((vk, flags, down, up, win_before, async_key, async_left, async_right, snapshot)) =
        trace
    {
        let win_after = WIN_DOWN.load(Ordering::Relaxed);
        let decision = if swallowed { "swallow" } else { "pass" };
        argentwin_shell::log::line(&format!(
            "key-trace vk=0x{vk:02X} flags=0x{flags:02X} injected={} extended={} action={} WIN_DOWN={win_before}->{win_after} async_vk=0x{:04X} async_lwin=0x{:04X} async_rwin=0x{:04X} decision={decision} callback_us={}",
            flags & LLKHF_INJECTED.0 != 0,
            flags & 0x01 != 0,
            if down {
                "down"
            } else if up {
                "up"
            } else {
                "other"
            },
            async_key as u16,
            async_left as u16,
            async_right as u16,
            started.elapsed().as_micros()
        ));
        if let Some(before) = snapshot {
            argentwin_shell::log::line(&format!("key-trace snap-before {before}"));
            let _ = thread::Builder::new()
                .name("argentwin-key-trace".into())
                .spawn(|| {
                    thread::sleep(Duration::from_millis(300));
                    argentwin_shell::log::line(&format!(
                        "key-trace snap-after {}",
                        foreground_snapshot()
                    ));
                });
        }
    }

    result
}

unsafe fn keyboard_inner(code: i32, wparam: WPARAM, lparam: LPARAM) -> (LRESULT, bool) {
    if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let injected = info.flags.0 & LLKHF_INJECTED.0 != 0;
        let vk = VIRTUAL_KEY(info.vkCode as u16);
        let message = wparam.0 as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let up = message == WM_KEYUP || message == WM_SYSKEYUP;
        // Windows owns Win+Arrow (Snap) and Ctrl+Win+Arrow (virtual
        // desktops). Let those chords pass before any of our shortcut
        // bookkeeping so they cannot be swallowed by stale hook state.
        let win_down = WIN_DOWN.load(Ordering::Relaxed)
            // Recover if another low-level hook consumed the Win key-up before
            // our hook saw it; otherwise Win+Arrow handling becomes stateful.
            || unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) < 0 }
            || unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) < 0 };
        if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) && win_down {
            WIN_ALONE.store(false, Ordering::Relaxed);
            // SAFETY: The system chord is forwarded unchanged.
            return (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false);
        }
        // Injected ones too: many keyboards' media keys arrive that way
        // (translated by a driver or Windows' HID service, scan code 0).
        // The shell never injects volume keys itself.
        if VOLUME_KEYS.load(Ordering::Relaxed)
            && let Some(step) = volume_key(vk)
        {
            // Held down, the key repeats: one step per repeat.
            if down {
                events::push(Event::VolumeKey(step));
            }
            return (LRESULT(1), true);
        }
        if !injected && STAR_PLAY.load(Ordering::Relaxed) && (vk == VK_RETURN || vk == VK_SPACE) {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_PLAY));
            }
            return (LRESULT(1), true);
        }
        // Star Play's arrows move between YES and NO.
        if !injected
            && STAR_PLAY.load(Ordering::Relaxed)
            && matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN)
        {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_TOGGLE));
            }
            return (LRESULT(1), true);
        }
        if !injected {
            // Enter and Space never reach the hidden taskbar (see the top).
            // Injected ones still do: opening the hidden icons sends Enter.
            if (vk == VK_RETURN || vk == VK_SPACE)
                && !WIN_DOWN.load(Ordering::Relaxed)
                && taskbar_in_front()
            {
                return (LRESULT(1), true);
            }
            let is_win = vk == VK_LWIN || vk == VK_RWIN;
            if is_win && down {
                if !WIN_DOWN.swap(true, Ordering::Relaxed) {
                    WIN_ALONE.store(true, Ordering::Relaxed);
                    events::push(Event::WinKey(true));
                }
            } else if is_win && up {
                WIN_DOWN.store(false, Ordering::Relaxed);
                events::push(Event::WinKey(false));
                let workspace = PENDING_WORKSPACE.swap(0, Ordering::Relaxed);
                let masked = if workspace > 0 {
                    events::push(Event::Workspace(workspace - 1));
                    true
                } else if WIN_ALONE.swap(false, Ordering::Relaxed)
                    && SUPER_TAP.load(Ordering::Relaxed)
                {
                    if !NUMBERS_SHOWN.load(Ordering::Relaxed) {
                        events::push(Event::SuperTap);
                    }
                    true
                } else {
                    false
                };
                // Masked so Explorer does not open Start (see the top).
                if masked && release_masked(vk, info.scanCode) {
                    return (LRESULT(1), true);
                }
            } else if down {
                WIN_ALONE.store(false, Ordering::Relaxed);
                if vk == VK_SPACE && LANGUAGE_KEY.load(Ordering::Relaxed) {
                    // The key's real state, not what the hook remembers: a
                    // release it missed must not eat the spaces typed later.
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    let win = win_held();
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // Held down it repeats: one step per press.
                    if win && !repeat {
                        SWALLOWED.store(vk.0, Ordering::Relaxed);
                        // Explorer never sees the space: without another key
                        // it would open Start on the release.
                        send_mask();
                        let step = if held(VK_SHIFT) { -1 } else { 1 };
                        events::push(Event::LanguageKey(step));
                    }
                    if win || repeat {
                        return (LRESULT(1), true);
                    }
                }
                // Win+1 … Win+9: the bar's apps, as on Windows' taskbar, which
                // is hidden. With Ctrl, workspaces.
                if (0x31..=0x39).contains(&vk.0) {
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    if win_held() && !held(VK_MENU) {
                        if !repeat {
                            let number = usize::from(vk.0 - 0x30);
                            SWALLOWED.store(vk.0, Ordering::Relaxed);
                            if held(VK_CONTROL) {
                                PENDING_WORKSPACE.store(number, Ordering::Relaxed);
                            } else {
                                // Explorer never sees the digit: the release
                                // would open Start.
                                send_mask();
                                events::push(Event::AppKey {
                                    index: number - 1,
                                    new: held(VK_SHIFT),
                                });
                            }
                        }
                        return (LRESULT(1), true);
                    }
                    if repeat {
                        return (LRESULT(1), true);
                    }
                }
            } else if up && vk.0 != 0 && SWALLOWED.load(Ordering::Relaxed) == vk.0 {
                SWALLOWED.store(0, Ordering::Relaxed);
                return (LRESULT(1), true);
            }
            if up && (vk == VK_CAPITAL || vk == VK_NUMLOCK) {
                events::push(Event::Service(crate::app::WM_LOCK_KEYS));
            }
        }
    }
    // SAFETY: Passes the event on unchanged.
    (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false)
}

/// Parses `ctrl+alt+end` style shortcuts.
fn parse(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = MOD_NOREPEAT;
    let mut key = None;
    for part in spec.to_ascii_lowercase().split('+').map(str::trim) {
        match part {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "super" | "meta" => modifiers |= MOD_WIN,
            "space" => key = Some(0x20),
            "enter" | "return" => key = Some(0x0D),
            "end" => key = Some(0x23),
            "home" => key = Some(0x24),
            "delete" | "del" => key = Some(0x2E),
            "insert" | "ins" => key = Some(0x2D),
            "escape" | "esc" => key = Some(0x1B),
            "tab" => key = Some(0x09),
            "left" => key = Some(VK_LEFT.0 as u32),
            "right" => key = Some(VK_RIGHT.0 as u32),
            "up" => key = Some(VK_UP.0 as u32),
            "down" => key = Some(VK_DOWN.0 as u32),
            f if f.len() >= 2
                && f.starts_with('f')
                && f[1..].parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) =>
            {
                key = f[1..].parse::<u32>().ok().map(|n| 0x6F + n);
            }
            c if c.len() == 1 => {
                let ch = c.chars().next()?.to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    key = Some(ch as u32);
                }
            }
            _ => return None,
        }
    }
    key.map(|key| (modifiers, key))
}

/// Windows' own window and desktop navigation must not be claimed by a
/// user-configured ArgentWin shortcut.
fn is_windows_navigation(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & MOD_WIN.0 != 0
        && matches!(
            VIRTUAL_KEY(key as u16),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
        )
}

impl Hooks {
    pub fn new(hwnd: HWND) -> Self {
        // SAFETY: A low-level hook needs no module; it runs on this thread,
        // which pumps messages.
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0) }.ok();
        Self {
            hook,
            hwnd,
            registered: Vec::new(),
        }
    }

    /// Registers the launcher's and the session menu's shortcuts and those
    /// of `commands` (see [`HOTKEY_COMMANDS`]). Returns the ones that could
    /// not be: another program or Windows has them.
    pub fn configure(&mut self, launcher: &str, session: &str, commands: &[&str]) -> Vec<String> {
        for id in self.registered.drain(..) {
            // SAFETY: Unregisters a hotkey this window registered.
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        let launcher = launcher.trim().to_ascii_lowercase();
        SUPER_TAP.store(launcher == "super", Ordering::Relaxed);
        let mut taken = Vec::new();
        let commands = (HOTKEY_COMMANDS..).zip(commands.iter().copied());
        for (id, spec) in [
            (HOTKEY_LAUNCHER, launcher.as_str()),
            (HOTKEY_SESSION, session),
        ]
        .into_iter()
        .chain(commands)
        {
            if spec == "super" || spec == "none" || spec.is_empty() {
                continue;
            }
            let registered = match parse(spec) {
                // A key alone (or with Shift) would be taken from typing.
                Some((modifiers, key)) if !types_nothing(modifiers, key) => Err("types text"),
                Some((modifiers, key)) if is_windows_navigation(modifiers, key) => {
                    Err("is reserved for Windows window and desktop navigation")
                }
                // SAFETY: Registers a hotkey for this window.
                Some((modifiers, key)) => unsafe {
                    RegisterHotKey(Some(self.hwnd), id, modifiers, key)
                        .map_err(|_| "is taken by another app")
                },
                None => Err("could not be read"),
            };
            match registered {
                Ok(()) => self.registered.push(id),
                Err(why) => {
                    argentwin_shell::log::line(&format!("shortcut `{spec}` {why}"));
                    taken.push(spec.to_string());
                }
            }
        }
        taken
    }
}

/// Whether a chord writes nothing in a text: with Ctrl, Alt or Windows, or a
/// function key.
fn types_nothing(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) != 0 || (0x70..=0x87).contains(&key)
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.configure("none", "none", &[]);
        if let Some(hook) = self.hook.take() {
            // SAFETY: Removes the hook installed in `new`.
            unsafe {
                let _ = UnhookWindowsHookEx(hook);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shortcuts() {
        assert_eq!(parse("alt+space"), Some((MOD_NOREPEAT | MOD_ALT, 0x20)));
        assert_eq!(
            parse("ctrl+alt+end"),
            Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 0x23))
        );
        assert_eq!(parse("win+f5"), Some((MOD_NOREPEAT | MOD_WIN, 0x74)));
        assert_eq!(
            parse("ctrl+x"),
            Some((MOD_NOREPEAT | MOD_CONTROL, u32::from(b'X')))
        );
        assert_eq!(parse("ctrl+banana"), None);
    }

    #[test]
    fn a_shortcut_never_takes_a_key_from_typing() {
        let ok = |spec| parse(spec).is_some_and(|(m, k)| types_nothing(m, k));
        assert!(ok("ctrl+shift+w") && ok("alt+k") && ok("f8") && ok("win+f5"));
        assert!(!ok("w") && !ok("shift+a") && !ok("space"));
    }

    #[test]
    fn key_trace_filter_covers_modifiers_and_navigation_keys_only() {
        for key in [
            0x5B, 0x5C, 0x25, 0x26, 0x27, 0x28, 0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4,
            0xA5,
        ] {
            assert!(is_trace_key(key), "missing trace key 0x{key:02X}");
        }
        for key in [0x31, 0x41, 0x5A, 0x2D, 0x70] {
            assert!(!is_trace_key(key), "unexpected trace key 0x{key:02X}");
        }
    }

    #[test]
    fn keeps_windows_arrow_chords_for_windows() {
        for key in ["left", "right", "up", "down"] {
            let Some(chord) = parse(&format!("win+{key}")) else {
                panic!("known Windows navigation chord should parse: win+{key}");
            };
            assert!(is_windows_navigation(chord.0, chord.1));
        }
        let Some(plain) = parse("ctrl+alt+end") else {
            panic!("known shortcut should parse: ctrl+alt+end");
        };
        assert!(!is_windows_navigation(plain.0, plain.1));
    }
}
