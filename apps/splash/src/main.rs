//! The installer's face. The installer (NSIS) starts this with its window's
//! handle and stays out of sight; this shows a small animated window with the
//! installer's own progress until it ends. If the installer fails, or asks
//! something, its window comes back.
//!
//! `norbanner-splash.exe --demo` shows it without installing anything.

#![windows_subsystem = "windows"]

mod scene;

use std::time::Instant;

use scene::{Picture, Progress, Scene};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{
                AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
                CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, GetMonitorInfoW,
                MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, SelectObject,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
                WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
            },
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            },
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetProcessDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::IsWindowEnabled,
            Shell::SHCreateMemStream,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumChildWindows, GetClassNameW,
                GetCursorPos, GetDlgItem, GetLastActivePopup, GetWindowTextW, HTCAPTION,
                HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, IsWindow, LWA_ALPHA,
                LoadCursorW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SMTO_ABORTIFHUNG,
                SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SendMessageW,
                SetForegroundWindow, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
                ULW_ALPHA, UpdateLayeredWindow, WM_CLOSE, WM_GETICON, WM_NCHITTEST, WM_SETICON,
                WM_USER, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{BOOL, HSTRING, Result, w},
};

/// Short installs still show the whole greeting.
const LEAST: f32 = 2.6;
const FADE: f32 = 0.3;
const PBM_GETRANGE: u32 = WM_USER + 7;
const PBM_GETPOS: u32 = WM_USER + 8;
/// The installer window's own button that closes it.
const CLOSE_BUTTON: i32 = 2;

extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        // It can be dragged from anywhere; closing it would not stop the
        // installer, so it does not close.
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_CLOSE => LRESULT(0),
        // SAFETY: Whatever else goes to Windows as it came.
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

/// A PNG at the size it is drawn.
fn picture(png: &[u8], width: u32, height: u32) -> Result<Picture> {
    let missing = || windows::core::Error::from_thread();
    // SAFETY: COM is up; the bytes and every object outlive the copy.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = SHCreateMemStream(Some(png)).ok_or_else(missing)?;
        let frame = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?
            .GetFrame(0)?;
        // Premultiplied before it is scaled, so edges keep their colour.
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&converter, width, height, WICBitmapInterpolationModeFant)?;
        let mut bytes = vec![0; (width * height * 4) as usize];
        scaler.CopyPixels(std::ptr::null(), width * 4, &mut bytes)?;
        Ok(Picture::from_bgra(width as usize, height as usize, &bytes))
    }
}

fn load(scale: f32) -> Result<Scene> {
    let px = |v: f32| (v * scale).round() as u32;
    let logo = picture(
        include_bytes!("../assets/logo.png"),
        px(scene::LOGO[2]),
        px(scene::LOGO[3]),
    )?;
    let name = picture(
        include_bytes!("../assets/name.png"),
        px(scene::NAME[2]),
        px(scene::NAME[3]),
    )?;
    Ok(Scene::new(scale, logo, name))
}

/// The installer's window, watched from outside.
struct Installer {
    window: HWND,
    bar: Option<HWND>,
    /// It has been seen working (its close button off).
    worked: bool,
    /// Since when its close button is on again: it failed.
    stopped: Option<Instant>,
}

enum State {
    Working(f32),
    Ended,
    Failed,
    /// It asks something in a box of its own.
    Asking(HWND),
}

impl Installer {
    fn new(window: HWND) -> Self {
        Self {
            window,
            bar: None,
            worked: false,
            stopped: None,
        }
    }

    fn ask(&self, to: HWND, message: u32) -> Option<f32> {
        let mut answer = 0;
        // SAFETY: Whole numbers only; it gives up on a busy window.
        let sent = unsafe {
            SendMessageTimeoutW(
                to,
                message,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                50,
                Some(&raw mut answer),
            )
        };
        (sent.0 != 0).then_some(answer as f32)
    }

    fn state(&mut self) -> State {
        // SAFETY: Questions about a window that may go at any moment.
        unsafe {
            if !IsWindow(Some(self.window)).as_bool() {
                return State::Ended;
            }
            let popup = GetLastActivePopup(self.window);
            if popup != self.window && !popup.is_invalid() {
                return State::Asking(popup);
            }
            let free = GetDlgItem(Some(self.window), CLOSE_BUTTON)
                .is_ok_and(|button| IsWindowEnabled(button).as_bool());
            self.worked |= !free;
            if self.worked && free {
                let since = *self.stopped.get_or_insert_with(Instant::now);
                if since.elapsed().as_secs_f32() > 0.7 {
                    return State::Failed;
                }
            } else {
                self.stopped = None;
            }
        }
        State::Working(self.progress())
    }

    fn progress(&mut self) -> f32 {
        // SAFETY: As above.
        if !self
            .bar
            .is_some_and(|bar| unsafe { IsWindow(Some(bar)) }.as_bool())
        {
            self.bar = progress_bar(self.window);
        }
        let Some(bar) = self.bar else { return 0.0 };
        match (self.ask(bar, PBM_GETPOS), self.ask(bar, PBM_GETRANGE)) {
            (Some(at), Some(most)) if most > 0.0 => (at / most).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// Brings its window back.
    fn reveal(&self) {
        // SAFETY: A window that may be gone; then nothing happens.
        unsafe {
            let _ = SetLayeredWindowAttributes(self.window, COLORREF(0), 255, LWA_ALPHA);
            let _ = SetForegroundWindow(self.window);
        }
    }
}

fn progress_bar(window: HWND) -> Option<HWND> {
    unsafe extern "system" fn look(child: HWND, found: LPARAM) -> BOOL {
        let mut name = [0; 32];
        // SAFETY: The buffer is as long as it says; `found` is the caller's.
        unsafe {
            let length = GetClassNameW(child, &mut name) as usize;
            if String::from_utf16_lossy(&name[..length]) == "msctls_progress32" {
                *(found.0 as *mut Option<HWND>) = Some(child);
                return false.into();
            }
        }
        true.into()
    }
    let mut found: Option<HWND> = None;
    // SAFETY: `found` outlives the walk, which ends before this returns.
    unsafe {
        let _ = EnumChildWindows(Some(window), Some(look), LPARAM(&raw mut found as isize));
    }
    found
}

/// The window, in the middle of the screen the pointer is on.
struct Face {
    window: HWND,
    scene: Scene,
    dc: windows::Win32::Graphics::Gdi::HDC,
    bits: *mut u8,
}

impl Face {
    fn new(title: &HSTRING) -> Result<Self> {
        // SAFETY: Plain window and bitmap creation; both live until the
        // program ends.
        unsafe {
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same)?;
            let scene = load(dpi as f32 / 96.0)?;
            let (width, height) = (scene.width as i32, scene.height as i32);

            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: w!("NorbannerSplash"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let area = info.rcWork;
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_APPWINDOW,
                w!("NorbannerSplash"),
                title,
                WS_POPUP,
                (area.left + area.right - width) / 2,
                (area.top + area.bottom - height) / 2,
                width,
                height,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &header, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bitmap.into());
            Ok(Self {
                window,
                scene,
                dc,
                bits: bits.cast(),
            })
        }
    }

    fn show(&mut self, t: f32, progress: f32, shown: f32) -> Result<()> {
        let size = SIZE {
            cx: self.scene.width as i32,
            cy: self.scene.height as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: The bitmap is as large as the scene and only used here.
        unsafe {
            let bytes =
                std::slice::from_raw_parts_mut(self.bits, self.scene.width * self.scene.height * 4);
            self.scene.draw(t, progress, shown, bytes);
            UpdateLayeredWindow(
                self.window,
                None,
                None,
                Some(&size),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

fn run(mut installer: Option<Installer>) -> Result<()> {
    let mut title = HSTRING::from("Norbanner");
    if let Some(installer) = &installer {
        let mut text = [0; 128];
        // SAFETY: The buffer is as long as it says.
        let length = unsafe { GetWindowTextW(installer.window, &mut text) } as usize;
        if length > 0 {
            title = HSTRING::from_wide(&text[..length]);
        }
    }
    let mut face = Face::new(&title)?;
    face.show(0.0, 0.0, 0.0)?;
    // SAFETY: Our own window; the icon stays the installer's.
    unsafe {
        if let Some(installer) = &installer {
            for size in [ICON_SMALL, ICON_BIG] {
                let size = WPARAM(size as usize);
                let icon = SendMessageW(installer.window, WM_GETICON, Some(size), None);
                SendMessageW(face.window, WM_SETICON, Some(size), Some(LPARAM(icon.0)));
            }
        }
        let _ = ShowWindow(face.window, SW_SHOW);
        let _ = SetForegroundWindow(face.window);
    }
    let start = Instant::now();
    let mut bar = Progress::default();
    let mut last = 0.0;
    let mut real = 0.0;
    let mut done = false;
    let mut aside = false;
    let mut leaving: Option<f32> = None;
    loop {
        let mut message = MSG::default();
        // SAFETY: This thread's own messages.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        let t = start.elapsed().as_secs_f32();
        if !done {
            match &mut installer {
                None => {
                    // The demo: something like a real install.
                    real = (t / 4.0).min(1.0);
                    done = t > 4.2;
                }
                Some(installer) => match installer.state() {
                    State::Working(at) => {
                        real = at;
                        if aside {
                            aside = false;
                            place(face.window, HWND_TOPMOST);
                        }
                    }
                    State::Ended => done = true,
                    State::Failed => {
                        installer.reveal();
                        return Ok(());
                    }
                    State::Asking(question) => {
                        if !aside {
                            aside = true;
                            place(face.window, HWND_NOTOPMOST);
                            place(face.window, question);
                        }
                    }
                },
            }
        }
        bar.step(real, done, t, t - last);
        last = t;
        if done && bar.shown >= 1.0 && t > LEAST {
            leaving.get_or_insert(t);
        }
        let out = leaving.map_or(0.0, |since| (t - since) / FADE);
        if out >= 1.0 {
            return Ok(());
        }
        let shown = (t / 0.2).min(1.0) * (1.0 - out);
        face.show(t, bar.shown, shown)?;
        // SAFETY: Waits for the screen's next frame.
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
    }
}

/// Puts the window right behind `after` (or in one of Windows' layers).
fn place(window: HWND, after: HWND) {
    // SAFETY: Only its place among the windows changes.
    unsafe {
        let _ = SetWindowPos(
            window,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn main() {
    let argument = std::env::args().nth(1).unwrap_or_default();
    let parent = argument.parse::<isize>().ok().map(|h| HWND(h as *mut _));
    if parent.is_none() && argument != "--demo" {
        return;
    }
    // SAFETY: Set once, before any window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    if run(parent.map(Installer::new)).is_err()
        && let Some(window) = parent
    {
        // Without a face, the installer shows its own.
        Installer::new(window).reveal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_load_at_any_scale() -> Result<()> {
        // SAFETY: COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for scale in [1.0, 1.25, 2.0] {
            let scene = load(scale)?;
            assert_eq!(scene.width, (scene::WIDTH * scale) as usize);
        }
        Ok(())
    }

    #[test]
    fn a_window_that_is_gone_has_ended() {
        let mut installer = Installer::new(HWND(0x7fff_fff0 as *mut _));
        assert!(matches!(installer.state(), State::Ended));
    }

    /// Writes moments of it as raw BGRA to the folder in `NORBANNER_PREVIEW`.
    #[test]
    #[ignore = "writes pictures; needs NORBANNER_PREVIEW"]
    fn preview() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let folder = std::path::PathBuf::from(std::env::var("NORBANNER_PREVIEW")?);
        // SAFETY: COM for this test thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for scale in [1.0, 1.5] {
            let scene = load(scale)?;
            let mut out = vec![0; scene.width * scene.height * 4];
            for (n, (t, progress)) in [(0.35, 0.03), (0.7, 0.15), (1.5, 0.45), (2.4, 0.8)]
                .into_iter()
                .enumerate()
            {
                scene.draw(t, progress, 1.0, &mut out);
                std::fs::write(folder.join(format!("splash-{n}-{scale}.bgra")), &out)?;
            }
            // All of it, at 20 frames a second.
            let mut film = Vec::new();
            let start = Instant::now();
            for n in 0..76 {
                let t = n as f32 / 20.0;
                scene.draw(t, t / 3.5, 1.0, &mut out);
                film.extend_from_slice(&out);
            }
            println!("scale {scale}: {:?} a frame", start.elapsed() / 76);
            std::fs::write(folder.join(format!("splash-film-{scale}.bgra")), film)?;
        }
        Ok(())
    }
}
