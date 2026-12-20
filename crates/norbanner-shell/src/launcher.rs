use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            },
            Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX, SetErrorMode},
            Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
                SendInput, VIRTUAL_KEY, VK_A, VK_B, VK_D, VK_ESCAPE, VK_LCONTROL, VK_LWIN, VK_N,
                VK_RETURN, VK_S, VK_TAB, VK_V, VK_W,
            },
            Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::{
                ASFW_ANY, AllowSetForegroundWindow, FindWindowW, GWL_EXSTYLE, GWL_STYLE,
                GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowPlacement,
                GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
                IsZoomed, PostMessageW, SET_WINDOW_POS_FLAGS, SMTO_ABORTIFHUNG, SW_MAXIMIZE,
                SW_MINIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
                SendMessageTimeoutW, SetForegroundWindow, SetWindowPlacement, SetWindowPos,
                ShowWindowAsync, SwitchToThisWindow, WINDOWPLACEMENT, WINDOWPLACEMENT_FLAGS,
                WM_CLOSE, WM_NULL, WPF_RESTORETOMAXIMIZED, WS_EX_TOPMOST, WS_THICKFRAME,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

#[derive(Debug, Error)]
#[error("no se pudo abrir `{id}` (código {code} del shell)")]
pub struct LaunchError {
    id: String,
    code: isize,
}

/// The dock never takes the focus, so Windows may refuse the foreground to the
/// app it starts and open it behind other windows. The click that asked for it
/// was the dock's, which lets the dock hand that right on.
pub(crate) fn allow_foreground() {
    // SAFETY: No pointers; failure only means Windows keeps its default.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

pub fn open(id: &str) -> Result<(), LaunchError> {
    shell_execute(w!("open"), target(id), None)
}

/// The Settings app's entry in `shell:AppsFolder`.
const SETTINGS_APP: &str = "shell:AppsFolder\\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// What to open for `id`. Windows' Settings opens through its `ms-settings:`
/// link, as Explorer opens it: activated as a packaged app from another
/// process, it failed on some machines with "Class not registered" (#37).
fn target(id: &str) -> &str {
    if id.eq_ignore_ascii_case(SETTINGS_APP) {
        "ms-settings:"
    } else {
        id
    }
}

/// Opens `id` on a thread of its own, as [`open`] does, without waiting: a
/// slow app, a Store app or the UAC prompt can take seconds to start, and the
/// shell's thread, which also reads the keyboard, must not stop for them.
/// A failure is written to the log.
pub fn open_detached(id: &str) {
    detached(id, false);
}

/// As [`open_detached`], as administrator (see [`open_as_admin`]).
pub fn open_as_admin_detached(id: &str) {
    detached(id, true);
}

fn detached(id: &str, admin: bool) {
    // The right to take the foreground is the shell's now, while the key or
    // click that asked for the app is the last input.
    allow_foreground();
    let target = id.to_owned();
    let started = std::thread::Builder::new()
        .name("norbanner-open".into())
        .spawn(move || {
            // ShellExecuteEx wants a single-threaded apartment for some
            // targets (shell extensions, DDE).
            // SAFETY: Initialised here and undone below on this same thread.
            let com =
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                    .is_ok();
            let opened = if admin {
                open_as_admin(&target)
            } else {
                open(&target)
            };
            if let Err(error) = opened {
                crate::log::line(&format!("{error}"));
            }
            if com {
                // SAFETY: Pairs with the successful initialisation above.
                unsafe { CoUninitialize() };
            }
        });
    if let Err(error) = started {
        crate::log::line(&format!("could not start opening {id}: {error}"));
    }
}

/// Opens `id` as administrator, with the UAC prompt, as the taskbar's
/// "Run as administrator" and Ctrl+Shift+click do.
pub fn open_as_admin(id: &str) -> Result<(), LaunchError> {
    shell_execute(w!("runas"), id, None)
}

fn shell_execute(verb: PCWSTR, id: &str, arguments: Option<&str>) -> Result<(), LaunchError> {
    allow_foreground();
    // SAFETY: Suppresses system modal error popups (e.g. broken shell extensions or missing ordinals).
    unsafe {
        let _ = SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
    }
    let file = HSTRING::from(id);
    let arguments = arguments.map(HSTRING::from);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // A disposable caller must finish activation (including DDE) before
        // its thread exits. This does not wait for the launched app to close.
        // SEE_MASK_FLAG_NO_UI suppresses shell error dialogs without hiding UAC prompts.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: arguments
            .as_ref()
            .map_or(PCWSTR::null(), |value| PCWSTR(value.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: The strings live for the duration of the call.
    unsafe { ShellExecuteExW(&mut request) }.map_err(|error| LaunchError {
        id: id.to_owned(),
        code: error.code().0 as isize,
    })
}

/// Opens `files` with the executable `app`.
pub fn open_with(app: &str, files: &[String]) -> Result<(), LaunchError> {
    let arguments: Vec<String> = files.iter().map(|file| format!("\"{file}\"")).collect();
    shell_execute(w!("open"), app, Some(&arguments.join(" ")))
}

/// `true` if the window in front belongs to a program running as
/// administrator (Task Manager, an admin terminal, an installer), or to one
/// the dock cannot even inspect, which is never less privileged.
#[must_use]
pub fn foreground_is_elevated() -> bool {
    // SAFETY: Read-only queries on the foreground window.
    let pid = unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        pid
    };
    process_is_elevated(pid)
}

/// See [`foreground_is_elevated`].
#[must_use]
pub fn process_is_elevated(pid: u32) -> bool {
    // SAFETY: Read-only queries; both handles are closed before returning.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return true;
        };
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok();
        let _ = CloseHandle(process);
        if !opened {
            return true;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0u32;
        let read = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(token);
        !read || elevation.TokenIsElevated != 0
    }
}

/// Presses the given keys together and releases them.
///
/// Windows drops simulated input aimed at a program running as administrator
/// (UIPI), so with one in front the Windows key did nothing. In that case the
/// dock first takes the focus itself, which it may because the user just
/// clicked it, and the keys then go to an ordinary process.
/// Opens Windows' clipboard history (Win+V) for the window in front.
pub fn open_clipboard_history() {
    tap(&[VK_LWIN, VK_V]);
}

/// Opens Windows' emoji panel (Win+.) for the text field in front.
pub fn open_emoji_panel() {
    tap(&[
        VK_LWIN,
        windows::Win32::UI::Input::KeyboardAndMouse::VK_OEM_PERIOD,
    ]);
}

pub(crate) fn tap(keys: &[VIRTUAL_KEY]) {
    if foreground_is_elevated() {
        // SAFETY: Looks up the dock's own window and focuses it.
        unsafe {
            if let Ok(dock) = FindWindowW(crate::shell_link::WINDOW_CLASS, None) {
                bring_to_front(dock);
            }
        }
    }
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&vk| key(vk, KEYBD_EVENT_FLAGS(0)))
        .chain(keys.iter().rev().map(|&vk| key(vk, KEYEVENTF_KEYUP)))
        .collect();
    // SAFETY: The array lives for the duration of the call.
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// Sends a mouse event that does nothing: Windows lets the program behind the
/// last input bring its window to the front.
pub fn claim_input() {
    let input = INPUT {
        r#type: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_MOUSE,
        ..Default::default()
    };
    // SAFETY: The array lives for the duration of the call.
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// Presses Esc: closes a Windows panel that has the focus.
pub fn press_escape() {
    tap(&[VK_ESCAPE]);
}

/// Opens the Windows Start menu, exactly as the Windows key does.
pub fn open_start_menu() {
    tap(&[VK_LWIN]);
}

/// Opens the Windows 11 quick settings panel (network, volume, battery): Win+A.
pub fn open_quick_settings() {
    tap(&[VK_LWIN, VK_A]);
}

/// Opens the notification center and calendar: Win+N on Windows 11. Windows
/// 10 keeps notifications in the Action Center, which is Win+A there.
pub fn open_notifications() {
    if crate::system::is_windows_11() {
        tap(&[VK_LWIN, VK_N]);
    } else {
        tap(&[VK_LWIN, VK_A]);
    }
}

/// Windows Search, as the taskbar's search button: Win+S.
pub fn open_search() {
    tap(&[VK_LWIN, VK_S]);
}

/// Task View (open windows and virtual desktops): Win+Tab.
pub fn open_task_view() {
    tap(&[VK_LWIN, VK_TAB]);
}

/// The Widgets board: Win+W.
pub fn open_widgets() {
    tap(&[VK_LWIN, VK_W]);
}

/// The sound output page of quick settings (Windows 11 22H2+): Win+Ctrl+V.
/// Windows 10 has no shortcut for its volume flyout, so it opens the sound
/// page of Settings instead.
pub fn open_sound() {
    if crate::system::is_windows_11() {
        tap(&[VK_LWIN, VK_LCONTROL, VK_V]);
    } else {
        let _ = open("ms-settings:sound");
    }
}

/// Opens the Windows Bluetooth settings page.
pub fn open_bluetooth() {
    let _ = open("ms-settings:bluetooth");
}

/// Shows the desktop, or brings the windows back: what the taskbar's corner
/// button does (Win+D).
pub fn show_desktop() {
    tap(&[VK_LWIN, VK_D]);
}

/// How long the taskbar takes to put the focus on its notification area.
const HIDDEN_ICONS_DELAY: Duration = Duration::from_millis(250);
/// How long the flyout is kept under the arrow while Windows finishes
/// opening it (it may place it again during its animation).
const HIDDEN_ICONS_HOLD: Duration = Duration::from_millis(1200);
/// Space between the menu bar and the flyout, in physical pixels.
const HIDDEN_ICONS_GAP: i32 = 6;
/// The hidden-icons flyout: Windows 11, then Windows 10.
const OVERFLOW_CLASSES: [PCWSTR; 2] = [
    w!("TopLevelWindowForOverflowXamlIsland"),
    w!("NotifyIconOverflowWindow"),
];

/// The notification area's hidden icons, the taskbar's "^" button: Win+B
/// moves the focus to that button and Enter opens it. The taskbar itself
/// stays invisible while Norbanner runs; only its flyout shows. Windows offers
/// no other way: the button is not exposed while the taskbar is hidden.
///
/// Windows opens the flyout at the bottom of the screen, above where the
/// taskbar would be, so it is then moved under the arrow that opened it:
/// `anchor` is the arrow's centre and the bottom of the menu bar.
///
/// A second click closes it, as with the taskbar's own button. Win+B with the
/// flyout open would instead move the focus, and the pointer, to its first
/// icon.
/// Opens or closes Windows' hidden-icons flyout, placed to the right of
/// `anchor.0` and centred on `anchor.1` (screen pixels).
pub fn toggle_hidden_icons(anchor: (i32, i32)) {
    let was_open = OVERFLOW_OPEN_AT_PRESS.swap(false, Ordering::Relaxed);
    if let Some(flyout) = open_overflow() {
        // SAFETY: Focuses the flyout so that Escape reaches it and not the
        // app the user was working in.
        unsafe {
            if GetForegroundWindow() != flyout {
                bring_to_front(flyout);
            }
            if GetForegroundWindow() == flyout {
                tap(&[VK_ESCAPE]);
            }
        }
        return;
    }
    if was_open {
        // The press itself already dismissed it.
        return;
    }
    // Win+B gives the hidden taskbar the focus on purpose: the dock must
    // leave it there until Enter has opened the flyout.
    OPENING_HIDDEN_ICONS.store(true, Ordering::Relaxed);
    tap(&[VK_LWIN, VK_B]);
    // The rest waits on its own short-lived thread so the dock never sleeps.
    std::thread::spawn(move || {
        std::thread::sleep(HIDDEN_ICONS_DELAY);
        tap(&[VK_RETURN]);
        let until = Instant::now() + HIDDEN_ICONS_HOLD;
        while Instant::now() < until {
            if let Some(flyout) = open_overflow() {
                keep_beside(flyout, anchor);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        OPENING_HIDDEN_ICONS.store(false, Ordering::Relaxed);
    });
}

/// From Win+B until the hidden-icons flyout has had time to open.
static OPENING_HIDDEN_ICONS: AtomicBool = AtomicBool::new(false);

/// Whether the taskbar has the focus because Norbanner is opening its
/// hidden-icons flyout (see `toggle_hidden_icons`).
#[must_use]
pub fn opening_hidden_icons() -> bool {
    OPENING_HIDDEN_ICONS.load(Ordering::Relaxed)
}

/// Gives the focus to the first of `windows` (front to back) that is on
/// screen, or to the desktop when none is, as a click on it would.
pub fn focus_front_or_desktop(windows: &[isize]) {
    // SAFETY: Read-only checks and one focus request; they have no effect on
    // a window that is gone, or when Windows refuses the request.
    unsafe {
        let front = windows
            .iter()
            .map(|&raw| HWND(raw as *mut _))
            .find(|&hwnd| {
                IsWindowVisible(hwnd).as_bool()
                    && !IsIconic(hwnd).as_bool()
                    && !crate::tracker::is_cloaked(hwnd)
            })
            .unwrap_or_else(|| GetShellWindow());
        if !front.is_invalid() {
            bring_to_front(front);
        }
    }
}

/// Whether the hidden-icons flyout was open when the mouse button went down
/// on the menu bar: if that press dismissed it, the click must not reopen it.
static OVERFLOW_OPEN_AT_PRESS: AtomicBool = AtomicBool::new(false);

/// Call on mouse-button down over the menu bar, before its click.
pub fn note_menu_bar_press() {
    OVERFLOW_OPEN_AT_PRESS.store(open_overflow().is_some(), Ordering::Relaxed);
}

/// The hidden-icons flyout, if it is open.
fn open_overflow() -> Option<HWND> {
    OVERFLOW_CLASSES.iter().find_map(|&class| {
        // SAFETY: Read-only window lookups.
        unsafe {
            FindWindowW(class, None)
                .ok()
                .filter(|&window| IsWindowVisible(window).as_bool())
        }
    })
}

/// Moves `flyout` (keeping its size) so it hangs centred under `anchor`,
/// inside the primary monitor. Does nothing once it is there.
/// Keeps the flyout to the right of `left`, centred on `center_y`, inside
/// the monitor holding that point.
fn keep_beside(flyout: HWND, (left, center_y): (i32, i32)) {
    let Some(monitor) = crate::system::monitor_at(POINT {
        x: left,
        y: center_y,
    })
    .or_else(crate::system::primary_monitor) else {
        return;
    };
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid out parameter.
    if unsafe { GetWindowRect(flyout, &mut rect) }.is_err() {
        return;
    }
    let height = rect.bottom - rect.top;
    let screen = monitor.screen;
    let left = left + HIDDEN_ICONS_GAP;
    let top = (center_y - height / 2).clamp(
        screen.top + HIDDEN_ICONS_GAP,
        (screen.bottom - HIDDEN_ICONS_GAP - height).max(screen.top),
    );
    if (rect.left, rect.top) == (left, top) {
        return;
    }
    // SAFETY: Moves a window of the same user session; its size and
    // z-order stay as Windows set them.
    unsafe {
        let _ = SetWindowPos(
            flyout,
            None,
            left,
            top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

pub fn reveal(path: &str) -> Result<(), LaunchError> {
    shell_execute(
        w!("open"),
        "explorer.exe",
        Some(&format!("/select,\"{path}\"")),
    )
}

/// Asks the windows to close, as the close button does; each app can prompt
/// the user to save changes.
pub fn close(windows: &[isize]) {
    for &hwnd in windows {
        // SAFETY: Only a message is sent; if the window no longer exists, the call has no effect.
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Ends the programs the windows belong to at once, as Task Manager does:
/// for one that does not answer. Returns whether every one could be ended
/// (Windows' own and those running as administrator cannot).
#[must_use]
pub fn end(windows: &[isize]) -> bool {
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, PROCESS_TERMINATE, TerminateProcess,
    };
    let mut pids: Vec<u32> = windows.iter().filter_map(|&w| window_process(w)).collect();
    pids.sort_unstable();
    pids.dedup();
    // SAFETY: The shell window query has no arguments.
    let explorer = window_process(unsafe { GetShellWindow() }.0 as isize);
    let mut ended = !pids.is_empty();
    for pid in pids {
        // SAFETY: The handle is closed before the next one. Explorer is the
        // desktop and the taskbar, and this program is the shell.
        unsafe {
            if pid == GetCurrentProcessId() || Some(pid) == explorer {
                ended = false;
                continue;
            }
            let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
                ended = false;
                continue;
            };
            ended &= TerminateProcess(process, 1).is_ok();
            let _ = CloseHandle(process);
        }
    }
    ended
}

/// The program a window belongs to. A Store app's window is a frame of
/// Windows' that every such app shares: the program is the one of the window
/// inside, and none is given when it cannot be found.
fn window_process(window: isize) -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW};
    let owner = |hwnd: HWND| {
        let mut pid = 0u32;
        // SAFETY: A read-only query on a window that may be gone.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        (pid != 0).then_some(pid)
    };
    let hwnd = HWND(window as *mut _);
    let mut class = [0u16; 64];
    // SAFETY: Read-only queries into a bounded local buffer.
    let len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    if String::from_utf16_lossy(&class[..len]) != "ApplicationFrameWindow" {
        return owner(hwnd);
    }
    // SAFETY: As above.
    let inside =
        unsafe { FindWindowExW(Some(hwnd), None, w!("Windows.UI.Core.CoreWindow"), None) }.ok()?;
    owner(inside)
}

/// Brings an app's windows to the foreground. `windows` is ordered from front
/// to back; the first window receives focus.
///
/// If all windows are minimized, restores only the first one, as macOS does.
pub fn activate(windows: &[isize]) {
    activate_with(windows, |front| {
        // SAFETY: The activation helper validates the handle before calling us.
        unsafe { bring_to_front(front) }
    });
}

fn activate_with(windows: &[isize], request_focus: impl FnOnce(HWND) -> bool) {
    let handles = || windows.iter().map(|&raw| HWND(raw as *mut _));
    // SAFETY: Requests targeting another process are queued, so its hung UI
    // cannot block the dock. Calls on a closed window fail without effect.
    unsafe {
        let valid = |hwnd: HWND| IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool();
        let Some(front) = handles()
            .find(|&hwnd| {
                valid(hwnd) && !IsIconic(hwnd).as_bool() && !crate::tracker::is_cloaked(hwnd)
            })
            .or_else(|| handles().find(|&hwnd| valid(hwnd) && !IsIconic(hwnd).as_bool()))
            .or_else(|| handles().find(|&hwnd| valid(hwnd)))
        else {
            return;
        };
        if IsIconic(front).as_bool() && !ShowWindowAsync(front, SW_RESTORE).as_bool() {
            // As in native Alt+Tab, this also restores elevated applications.
            SwitchToThisWindow(front, true);
        }
        // Restoration and focus are separate requests. A transient shell
        // flyout can reject activation, but must not leave the app minimized.
        if !request_focus(front) {
            return;
        }
        // Foreground activation is asynchronous across input queues. Wait
        // briefly for it to settle; never stack background peers on refusal.
        if SendMessageTimeoutW(
            front,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            100,
            None,
        )
        .0 == 0
        {
            return;
        }
        stack_group_behind(front, windows, || GetForegroundWindow());
    }
}

/// Requests focus, right after the click or key that asked for it. Windows
/// gives the foreground only to the program behind the last input, and may
/// refuse it to the dock (which never takes the focus): with a window in
/// front, often a maximized one, the app then stayed behind it. Refused, the
/// dock makes an input of its own and asks once more, then switches to it
/// as Alt+Tab does. Nothing is asked later, so a later user action, such as
/// Alt+Tab, still wins.
unsafe fn bring_to_front(hwnd: HWND) -> bool {
    // SAFETY: Calls on another window; they fail without effect if it is gone.
    unsafe {
        if SetForegroundWindow(hwnd).as_bool() {
            return true;
        }
        claim_input();
        if SetForegroundWindow(hwnd).as_bool() {
            return true;
        }
        crate::log::line("Windows refused the foreground twice; switching as Alt+Tab does");
        SwitchToThisWindow(hwnd, true);
        GetForegroundWindow() == hwnd
    }
}

/// Stack peers beneath the confirmed foreground window, never above it.
/// This also keeps all peers behind the next app when native Alt+Tab wins.
fn stack_group_behind(front: HWND, windows: &[isize], foreground: impl Fn() -> HWND) {
    // SAFETY: Read-only checks and queued positioning of live top-level windows.
    unsafe {
        if foreground() != front || GetWindowLongW(front, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0
        {
            return;
        }
        let mut previous = front;
        for &raw in windows {
            let hwnd = HWND(raw as *mut _);
            if foreground() != front {
                break;
            }
            if hwnd == front
                || !IsWindow(Some(hwnd)).as_bool()
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || crate::tracker::is_cloaked(hwnd)
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0
            {
                continue;
            }
            if SetWindowPos(
                hwnd,
                Some(previous),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
            )
            .is_ok()
            {
                previous = hwnd;
            }
        }
    }
}

/// Minimizes an app's windows, as clicking the active app's taskbar button
/// does. Asynchronous, so an app that is not responding cannot block the dock.
pub fn minimize(windows: &[isize]) {
    for &raw in windows {
        let hwnd = HWND(raw as *mut _);
        // SAFETY: Calls on another window; they fail without effect if it is gone.
        unsafe {
            if IsWindowVisible(hwnd).as_bool()
                && !IsIconic(hwnd).as_bool()
                && !crate::tracker::is_cloaked(hwnd)
            {
                let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
            }
        }
    }
}

/// A monitor's work area.
fn work_area(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Read-only query with a valid output.
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then_some(info.rcWork)
}

/// Where a window that was at `rect` in the work area `from` starts in `to`,
/// now `size` large: the same place in proportion, whole inside if it fits.
fn placed(rect: RECT, from: RECT, size: (i32, i32), to: RECT) -> (i32, i32) {
    let axis = |(a, b): (i32, i32), (f0, f1): (i32, i32), length: i32, (t0, t1): (i32, i32)| {
        // How much of the free room is before it.
        let free = f64::from((f1 - f0) - (b - a));
        let share = if free > 0.0 {
            (f64::from(a - f0) / free).clamp(0.0, 1.0)
        } else {
            0.5
        };
        t0 + (f64::from((t1 - t0 - length).max(0)) * share).round() as i32
    };
    (
        axis(
            (rect.left, rect.right),
            (from.left, from.right),
            size.0,
            (to.left, to.right),
        ),
        axis(
            (rect.top, rect.bottom),
            (from.top, from.bottom),
            size.1,
            (to.top, to.bottom),
        ),
    )
}

/// Takes an app's windows to `monitor` (an `HMONITOR`) and brings them
/// forward. A maximized window is maximized there, and a minimized one comes
/// back. On a thread of its own: an app that does not answer keeps nobody
/// waiting.
pub fn move_to_monitor(windows: &[isize], monitor: isize) {
    claim_input();
    let windows = windows.to_vec();
    let _ = std::thread::Builder::new()
        .name("move-windows".into())
        .spawn(move || {
            for &hwnd in &windows {
                move_window(HWND(hwnd as *mut _), HMONITOR(monitor as *mut _));
            }
            activate(&windows);
        });
}

fn move_window(hwnd: HWND, target: HMONITOR) {
    let Some(to) = work_area(target) else {
        return;
    };
    // SAFETY: Calls on another program's window; they fail without effect if
    // it is gone, hung or running as administrator.
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() || !answers(hwnd) {
            return;
        }
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut placement).is_err() {
            return;
        }
        let maximized = IsZoomed(hwnd).as_bool()
            || (IsIconic(hwnd).as_bool() && placement.flags.contains(WPF_RESTORETOMAXIMIZED));
        // Neither a maximized nor a minimized window can be moved: first
        // back to its normal size.
        if maximized || IsIconic(hwnd).as_bool() {
            placement.length = size_of::<WINDOWPLACEMENT>() as u32;
            placement.flags = WINDOWPLACEMENT_FLAGS(0);
            placement.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            let _ = SetWindowPlacement(hwnd, &placement);
        }
        let from = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut rect = RECT::default();
        if from != target
            && let Some(from) = work_area(from)
            && GetWindowRect(hwnd, &mut rect).is_ok()
        {
            let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
            // By the app's own thread: moved by ours, a window that Windows
            // stretches for the other scale is left with black strips along
            // its border.
            let quiet = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
            // Only moved: on a monitor of another scale the app, or Windows
            // for it, gives it its size there. A size of ours would leave a
            // black border around a window that cannot be resized.
            let (x, y) = placed(rect, from, size(rect), to);
            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, quiet | SWP_NOSIZE);
            let mut there = rect;
            if arrives(hwnd, target) && GetWindowRect(hwnd, &mut there).is_ok() {
                let (w, h) = size(there);
                let resizable = GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0;
                let fit = if resizable {
                    (w.min(to.right - to.left), h.min(to.bottom - to.top))
                } else {
                    (w, h)
                };
                let keep = if fit == (w, h) {
                    SWP_NOSIZE
                } else {
                    SET_WINDOW_POS_FLAGS(0)
                };
                let (x, y) = placed(rect, from, fit, to);
                let _ = SetWindowPos(hwnd, None, x, y, fit.0, fit.1, quiet | keep);
            }
        }
        if maximized {
            let _ = ShowWindowAsync(hwnd, SW_MAXIMIZE);
        }
    }
}

/// Waits for a window to get to a monitor, for as long as one takes to answer.
fn arrives(hwnd: HWND, target: HMONITOR) -> bool {
    let start = std::time::Instant::now();
    // SAFETY: Read-only query on a window handle.
    while unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) } != target {
        if start.elapsed() > Duration::from_secs(1) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // The move is over, its new size included, once it answers again.
    answers(hwnd)
}

/// Whether a window's program handles its messages.
fn answers(hwnd: HWND) -> bool {
    // SAFETY: An empty message with a time limit.
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        )
    }
    .0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, EnumWindows, HWND_TOP, HWND_TOPMOST, ShowWindow,
            WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
        },
        core::BOOL,
    };

    #[test]
    fn a_moved_window_keeps_its_place_and_fits() {
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let big = rect(0, 0, 1920, 1080);
        let side = rect(1920, 0, 3286, 768);
        // Against the far corner it stays there.
        let at = placed(rect(1120, 480, 1920, 1080), big, (800, 600), side);
        assert_eq!(at, (2486, 168));
        // Larger than the other monitor: from its corner.
        let at = placed(rect(0, 0, 1900, 1000), big, (1900, 1000), side);
        assert_eq!(at, (1920, 0));
        // Another size there, as on another scale: the middle stays so.
        let fine = rect(-3840, 0, 0, 2160);
        let at = placed(rect(560, 240, 1360, 840), big, (1600, 1200), fine);
        assert_eq!(at, (-2720, 480));
        // Partly off the screen: whole on the other.
        let at = placed(rect(-200, -50, 600, 550), big, (800, 600), side);
        assert_eq!(at, (1920, 0));
    }

    #[test]
    fn settings_opens_through_its_link() {
        assert_eq!(target(SETTINGS_APP), "ms-settings:");
        assert_eq!(target(&SETTINGS_APP.to_uppercase()), "ms-settings:");
        let other = "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        assert_eq!(target(other), other);
    }

    struct Desktop {
        windows: Vec<HWND>,
    }

    impl Desktop {
        fn new() -> windows::core::Result<Self> {
            let mut desktop = Self {
                windows: Vec::new(),
            };
            // Only test-owned windows are moved or activated. The third covers
            // both side-by-side peers, like a maximized browser.
            for (index, (x, width)) in [(40, 240), (280, 240), (40, 480)].into_iter().enumerate() {
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_TOOLWINDOW,
                        w!("STATIC"),
                        &HSTRING::from(format!("Norbanner stacking test {index}")),
                        WS_OVERLAPPEDWINDOW,
                        x,
                        40,
                        width,
                        240,
                        None,
                        None,
                        None,
                        None,
                    )?
                };
                desktop.windows.push(hwnd);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
            }
            Ok(desktop)
        }

        fn order(&self) -> windows::core::Result<Vec<isize>> {
            unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
                // SAFETY: The vector outlives the synchronous enumeration.
                unsafe {
                    (*(data.0 as *mut Vec<isize>)).push(hwnd.0 as isize);
                }
                true.into()
            }
            let mut order: Vec<isize> = Vec::new();
            unsafe {
                EnumWindows(Some(collect), LPARAM(&raw mut order as isize))?;
            }
            order.retain(|raw| self.windows.iter().any(|hwnd| hwnd.0 as isize == *raw));
            Ok(order)
        }
    }

    impl Drop for Desktop {
        fn drop(&mut self) {
            unsafe {
                for &hwnd in &self.windows {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires a Windows desktop; cloaks only a test-owned window without taking focus"]
    fn native_workspace_activation_prefers_visible_peers_and_preserves_background_cloaks()
    -> windows::core::Result<()> {
        use std::cell::Cell;
        use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};

        let desktop = Desktop::new()?;
        let [cloaked, visible, _] = desktop.windows[..] else {
            unreachable!("three test windows");
        };
        let cloak = windows::core::BOOL::from(true);
        // SAFETY: Only the fixture's own window is cloaked, never user apps.
        unsafe {
            DwmSetWindowAttribute(
                cloaked,
                DWMWA_CLOAK,
                (&raw const cloak).cast(),
                size_of::<windows::core::BOOL>() as u32,
            )?;
        }
        assert!(crate::tracker::is_cloaked(cloaked));
        let group = [cloaked.0 as isize, visible.0 as isize];
        let selected = Cell::new(HWND::default());
        activate_with(&group, |target| {
            selected.set(target);
            false // Record the request without changing the user's foreground.
        });
        assert_eq!(selected.get(), visible);
        activate_with(&group[..1], |target| {
            selected.set(target);
            false
        });
        assert_eq!(
            selected.get(),
            cloaked,
            "a remote-only window remains activatable"
        );
        let before = desktop.order()?;
        stack_group_behind(visible, &group, || visible);
        assert_eq!(desktop.order()?, before, "do not reposition a cloaked peer");
        minimize(&group[..1]);
        assert!(!unsafe { IsIconic(cloaked) }.as_bool());
        assert!(crate::tracker::is_cloaked(cloaked));
        Ok(())
    }

    #[test]
    #[ignore = "Requires a Windows desktop; briefly restores only a test-owned window"]
    fn native_minimized_window_restores_even_when_the_focus_request_is_refused()
    -> windows::core::Result<()> {
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SW_SHOWMINNOACTIVE,
        };
        let desktop = Desktop::new()?;
        let target = desktop.windows[0];
        // SAFETY: Minimize only a window this fixture owns without activating it.
        unsafe {
            let _ = ShowWindow(target, SW_SHOWMINNOACTIVE);
        }
        assert!(unsafe { IsIconic(target) }.as_bool());
        activate_with(&[target.0 as isize], |_| false);
        let deadline = Instant::now() + Duration::from_millis(300);
        let mut message = MSG::default();
        // SAFETY: Drain this test thread's queue so asynchronous restoration
        // can complete. All windows are destroyed by the fixture afterwards.
        while unsafe { IsIconic(target) }.as_bool() && Instant::now() < deadline {
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            std::thread::yield_now();
        }
        assert!(!unsafe { IsIconic(target) }.as_bool());
        Ok(())
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop; positions only test-owned windows"]
    fn native_group_should_not_restack_after_foreground_changes() -> windows::core::Result<()> {
        let desktop = Desktop::new()?;
        let [left, right, cover] = desktop.windows[..] else {
            unreachable!("three test windows");
        };
        let group = [right.0 as isize, left.0 as isize];
        // Inject the foreground identity to exercise the real native stacking
        // without fighting the foreground lock or interrupting the user's app.
        unsafe {
            SetWindowPos(
                right,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )?;
        }
        stack_group_behind(right, &group, || right);
        assert_eq!(
            desktop.order()?,
            [right.0 as isize, left.0 as isize, cover.0 as isize]
        );
        // The next app's position must cover both side-by-side peers.
        unsafe {
            SetWindowPos(
                cover,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )?;
        }
        let order = desktop.order()?;
        assert_eq!(order[0], cover.0 as isize);
        // A stale activation must not restack the old group over the browser.
        stack_group_behind(right, &group, || cover);
        assert_eq!(desktop.order()?, order);
        // An app's explicit always-on-top choice must not spread to peers.
        unsafe {
            SetWindowPos(
                left,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )?;
        }
        stack_group_behind(left, &[left.0 as isize, right.0 as isize], || left);
        assert_eq!(
            unsafe { GetWindowLongW(right, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0,
            0
        );
        Ok(())
    }
}
