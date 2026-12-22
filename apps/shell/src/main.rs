//! ArgentWin: a Caelestia-style desktop shell for Windows.
//!
//! A frame around every screen, a vertical bar on the left and drawers that
//! grow out of the frame's edges (dashboard at the top, launcher at the
//! bottom, session menu and sliders on the right), coloured with Material
//! You from the wallpaper.
//!
//! Usage:
//! - `argentwin`                      starts the shell
//! - `argentwin shell <command>`      sends a command to the running shell,
//!   e.g. `argentwin shell drawers toggle launcher`
//!   or `argentwin shell desktop edit on`
//! - `argentwin --quit`               closes the running shell
//! - `argentwin --restore`            restores the Windows taskbar and work area
//! - `argentwin --recover`            replaces a stuck shell with a fresh one
//! - `argentwin --autostart on|off`   starts the shell with Windows, or not
//! - `argentwin --guard <pid>`        internal watchdog process
//! - `argentwin --claude-status [--tee]` saves the Claude Code plan quota from
//!   the status-line input; `--tee` passes the input through unchanged

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod backdrop;
mod bluetooth;
mod desktop;
mod draft;
mod dragdrop;
mod events;
mod exclusive;
mod flyouts;
mod guard;
mod hotkeys;
mod icons;
mod layout;
mod license;
mod live_wallpaper;
mod lyrics;
mod media;
mod menu;
mod modules;
mod notes;
mod pace;
mod picker;
mod popup;
mod previews;
mod render;
mod screen;
mod shelf;
mod state;
mod strings;
mod tokens;
mod tray_host;
mod ui;
mod weather;

use std::{
    env, io,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use argentwin_shell::{autostart, shell_link, taskbar, workarea};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, PHANDLER_ROUTINE, SetConsoleCtrlHandler},
            Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX, SetErrorMode},
            Threading::CreateMutexW,
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::{
                DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, PostThreadMessageW,
                TranslateMessage, WM_QUIT, WaitMessage,
            },
        },
    },
    core::{BOOL, Owned, w},
};

/// Passed by the watchdog when it restarts the shell after a failure.
pub const RECOVERED_FLAG: &str = "--recovered";

static SHELL_THREAD_ID: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn console_control(ctrl_type: u32) -> BOOL {
    if !matches!(ctrl_type, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        return BOOL(0);
    }
    let thread_id = SHELL_THREAD_ID.load(Ordering::Relaxed);
    if thread_id == 0 {
        return BOOL(0);
    }
    // SAFETY: The main thread created its message queue before installing this
    // handler. Posting WM_QUIT makes it run the normal App::drop cleanup path.
    if unsafe { PostThreadMessageW(thread_id, WM_QUIT, Default::default(), Default::default()) }
        .is_ok()
    {
        BOOL(1)
    } else {
        BOOL(0)
    }
}

fn main() -> Result<()> {
    // Suppress system modal error dialogs from third-party shell extensions.
    // SAFETY: Affects the process error mode only.
    unsafe {
        let _ = SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some(guard::FLAG) => {
            let pid = args
                .get(1)
                .and_then(|pid| pid.parse().ok())
                .context("--guard needs the shell's process id")?;
            let attempt = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(0);
            return guard::run(pid, attempt);
        }
        Some("--restore") => {
            workarea::restore_all();
            taskbar::give_back();
            desktop::hide_windows_icons(false);
            return Ok(());
        }
        Some("--recover") => return guard::recover_existing(),
        Some("--quit") => {
            shell_link::send("quit");
            return Ok(());
        }
        Some("--autostart") => {
            let exe = env::current_exe()?;
            return match args.get(1).map(String::as_str) {
                Some("on") => Ok(autostart::set(Some(&exe.display().to_string()))?),
                Some("off") => Ok(autostart::set(None)?),
                _ => bail!("usage: argentwin --autostart on|off"),
            };
        }
        Some("shell") => {
            let command = args[1..].join(" ");
            return match shell_link::send(&command) {
                Some(1) => Ok(()),
                Some(_) => bail!("the shell does not know `{command}`"),
                None => bail!("ArgentWin is not running"),
            };
        }
        Some("--claude-status") => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs() as i64);
            let tee = args.get(1).is_some_and(|arg| arg == "--tee");
            let path = argentwin_config::quota::default_path();
            let stdin = io::stdin().lock();
            if let Err(error) =
                argentwin_config::quota::capture(stdin, &mut io::stdout().lock(), tee, &path, now)
            {
                argentwin_shell::log::line(&format!("claude status: {error}"));
                argentwin_shell::log::flush();
            }
            return Ok(());
        }
        Some(RECOVERED_FLAG) => {
            // A graphics driver that restarted needs a moment: without it the
            // shell would go on drawing with the processor, slowly.
            render::wait_for_hardware();
            return run(Some(args.get(1).and_then(|n| n.parse().ok()).unwrap_or(0)));
        }
        _ => {}
    }
    run(None)
}

/// One turn of the shell, from inside the message loop Windows runs while
/// files are dragged out of the shelf.
unsafe fn step(shell: *mut ()) {
    // SAFETY: `run` lends its `App` for the drag's length.
    let app = unsafe { &mut *shell.cast::<app::App>() };
    while let Some(event) = events::pop() {
        app.handle(event);
    }
    app.handle(events::Event::PointerMoved);
    app.keep_polling();
    if app.wants_frame() {
        app.render();
    }
}

/// `recovered`: brought back by the guard, after this many short-lived shells
/// in a row.
fn run(recovered: Option<u32>) -> Result<()> {
    // SAFETY: Process-wide setup before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Drag and drop with other programs.
        if let Err(error) = windows::Win32::System::Ole::OleInitialize(None) {
            argentwin_shell::log::line(&format!("drag and drop: {error}"));
        }
    }
    // One shell per session.
    // SAFETY: The mutex lives until the process exits.
    let _mutex = unsafe { Owned::new(CreateMutexW(None, true, w!("Local\\ArgentWin.Shell"))?) };
    // SAFETY: Reads the error of the call just made.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Already running: a second launch opens the launcher, like a dock
        // click would.
        shell_link::send("drawers toggle launcher");
        return Ok(());
    }
    if !license::require() {
        // A shell restarted by the watchdog may have left the taskbar hidden.
        workarea::restore_all();
        taskbar::give_back();
        desktop::hide_windows_icons(false);
        return Ok(());
    }
    let guard = guard::spawn(recovered.unwrap_or(0))
        .map_err(|error| argentwin_shell::log::line(&format!("no watchdog: {error:#}")))
        .ok();
    argentwin_shell::log::line("shell starting");
    let mut message = MSG::default();
    // Ensure the UI thread has a message queue before a console control event
    // can post WM_QUIT to it.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_REMOVE);
    }
    SHELL_THREAD_ID.store(
        unsafe { windows::Win32::System::Threading::GetCurrentThreadId() },
        Ordering::Relaxed,
    );
    // GUI launches without a console simply keep running if registration fails.
    let console_handler: PHANDLER_ROUTINE = Some(console_control);
    let handler_registered = unsafe { SetConsoleCtrlHandler(console_handler, true) }.is_ok();
    let mut app = app::App::new(recovered.is_some())?;
    loop {
        // Handle everything pending (input included) before each frame.
        // SAFETY: Standard message pump on this thread.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    app.quit = true;
                    break;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        while let Some(event) = events::pop() {
            app.handle(event);
        }
        if app.quit {
            break;
        }
        if let Some(files) = app.drag_out.take() {
            let shell: *mut app::App = &mut app;
            // SAFETY: `app` is only used through `shell` until it returns.
            unsafe { dragdrop::drag_files(&files, step, shell.cast()) };
            app.drag_ended();
            continue;
        }
        app.keep_polling();
        if app.wants_frame() {
            app.render();
        } else {
            // SAFETY: Blocks until a message arrives.
            unsafe {
                let _ = WaitMessage();
            }
        }
    }
    if handler_registered {
        // SAFETY: Removes the process handler registered above.
        let _ = unsafe { SetConsoleCtrlHandler(console_handler, false) };
    }
    SHELL_THREAD_ID.store(0, Ordering::Relaxed);
    if !app.gpu_lost
        && let Some(guard) = &guard
    {
        guard.say_farewell();
    }
    drop(app);
    argentwin_shell::log::flush();
    Ok(())
}
