//! The desktop wallpaper: which one is set, its colours (the shell's
//! Material You source) and changing it from the launcher's switcher.

use std::{
    collections::HashSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};

use windows::{
    Win32::{
        System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree},
        UI::{
            Shell::{DesktopWallpaper, IDesktopWallpaper},
            WindowsAndMessaging::{
                SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    },
    core::{HSTRING, PCWSTR},
};

use crate::icons::IconImage;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 10] = [
    "jpg", "jpeg", "png", "bmp", "webp", "jxr", "gif", "tif", "tiff", "jfif",
];
const VIDEO_EXTENSIONS: [&str; 7] = ["mp4", "m4v", "webm", "mkv", "mov", "wmv", "avi"];

/// What a file is as a wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    /// Set as Windows' own wallpaper.
    Image,
    /// Played by the shell.
    Gif,
    /// Played by the shell.
    Video,
}

impl Media {
    /// Whether the shell plays it, instead of Windows showing it.
    #[must_use]
    pub fn moves(self) -> bool {
        self != Self::Image
    }
}

/// What `path` is as a wallpaper, by its extension; `None` for other files.
#[must_use]
pub fn media(path: &Path) -> Option<Media> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext == "gif" {
        Some(Media::Gif)
    } else if VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        Some(Media::Video)
    } else {
        IMAGE_EXTENSIONS
            .contains(&ext.as_str())
            .then_some(Media::Image)
    }
}

/// The wallpaper file of the primary desktop. Windows names the file it was
/// set from, which may be gone, or no file at all (Spotlight, a picture per
/// screen): the copy it keeps of what it shows is used then.
#[must_use]
pub fn current() -> Option<PathBuf> {
    named().or_else(|| {
        let kept = PathBuf::from(std::env::var_os("APPDATA")?)
            .join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
        // An empty name is a plain colour: the kept copy is an old picture.
        (has_picture() && kept.is_file()).then_some(kept)
    })
}

/// Whether Windows shows a picture on the desktop, and not a plain colour.
fn has_picture() -> bool {
    // SAFETY: Documented shell object and a read-only call; the returned
    // string is freed once read.
    unsafe {
        let Ok(desktop) =
            CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        else {
            return false;
        };
        let Ok(monitor) = desktop.GetMonitorDevicePathAt(0) else {
            return false;
        };
        let path = desktop.GetWallpaper(PCWSTR(monitor.0));
        CoTaskMemFree(Some(monitor.0.cast()));
        path.is_ok_and(|path| {
            let set = !path.is_null() && *path.0 != 0;
            CoTaskMemFree(Some(path.0.cast()));
            set
        })
    }
}

/// The file Windows was told to show, if it is still there.
fn named() -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    // SAFETY: The buffer is valid for its length in characters.
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            Some(buffer.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let path = PathBuf::from(String::from_utf16_lossy(&buffer[..len]));
    path.is_file().then_some(path)
}

/// The wallpaper Wallpaper Engine shows, when it runs: its file for an image
/// wallpaper, or the project's preview for a scene or a video (which cannot
/// be decoded here). It is what the user sees, so it is the better colour
/// source than the static wallpaper behind it.
#[must_use]
pub fn engine() -> Option<PathBuf> {
    let dir = engine_folder()?;
    let config: serde_json::Value =
        serde_json::from_slice(&read_limited(&dir.join("config.json"))?).ok()?;
    engine_current(&config)
}

/// Wallpaper Engine's folder, from its running program.
pub fn engine_folder() -> Option<PathBuf> {
    engine_program()?.parent().map(Path::to_path_buf)
}

/// Wallpaper Engine's folder while it shows a wallpaper: the visible one is
/// its own then, and the desktop behind it must be left alone. Open with no
/// wallpaper chosen it shows nothing, and gets in nobody's way.
#[must_use]
pub fn engine_showing() -> Option<PathBuf> {
    let dir = engine_folder()?;
    let config = read_limited(&dir.join("config.json"))
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    // Settings that cannot be read: it runs, so it most likely shows one.
    config
        .is_none_or(|config| engine_shows(&config))
        .then_some(dir)
}

/// Whether a wallpaper is chosen in Wallpaper Engine's config. One without
/// the list (another version's) counts as chosen.
fn engine_shows(config: &serde_json::Value) -> bool {
    engine_selected(config).is_none_or(|selected| {
        selected.values().any(|monitor| {
            monitor
                .get("file")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|file| !file.is_empty())
        })
    })
}

/// The wallpapers chosen in Wallpaper Engine's config, one per monitor.
fn engine_selected(
    config: &serde_json::Value,
) -> Option<&serde_json::Map<String, serde_json::Value>> {
    // The file is per user: `<user>/general/wallpaperconfig/…`.
    let users = config.as_object()?;
    let me = std::env::var("USERNAME").unwrap_or_default();
    let general = users
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&me))
        .or_else(|| users.iter().next())
        .and_then(|(_, user)| user.get("general"))?;
    general
        .get("wallpaperconfig")?
        .get("selectedwallpapers")?
        .as_object()
}

/// The current wallpaper in Wallpaper Engine's config, as a file that can be
/// decoded here.
fn engine_current(config: &serde_json::Value) -> Option<PathBuf> {
    let selected = engine_selected(config)?;
    // One wallpaper per monitor; the shell has a single colour scheme, so
    // the main monitor decides it, or the first one with a wallpaper.
    let file = PathBuf::from(
        selected
            .get("Monitor0")
            .and_then(|monitor| monitor.get("file"))
            .or_else(|| selected.values().find_map(|monitor| monitor.get("file")))?
            .as_str()?,
    );
    if matches!(media(&file), Some(Media::Image | Media::Gif)) && file.is_file() {
        return Some(file);
    }
    // A scene (`.pkg`) or a video has no image to decode: its project's
    // preview is what the folder shows in Wallpaper Engine's browser.
    let folder = file.parent()?;
    ["preview.jpg", "preview.png", "preview.gif", "preview.webp"]
        .into_iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file())
}

/// The path of Wallpaper Engine's running program, if it runs. Looked for
/// every few seconds: only the programs started since the last look are
/// asked their name, as asking all of them kept the processor busy.
fn engine_program() -> Option<PathBuf> {
    /// The programs that are not it, and the one that is.
    type Known = (HashSet<u32>, Option<(u32, PathBuf)>);
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let running = processes()?;
    let mut known = KNOWN.lock().ok()?;
    let (others, engine) = known.get_or_insert_default();
    if engine.as_ref().is_some_and(|(id, _)| !running.contains(id)) {
        *engine = None;
    }
    others.retain(|id| running.contains(id));
    if engine.is_none() {
        for id in running {
            if others.contains(&id) {
                continue;
            }
            match process_path(id).filter(|path| is_engine(path)) {
                Some(path) => {
                    *engine = Some((id, path));
                    break;
                }
                None => {
                    others.insert(id);
                }
            }
        }
    }
    engine.as_ref().map(|(_, path)| path.clone())
}

fn is_engine(program: &Path) -> bool {
    program.file_name().is_some_and(|name| {
        ["wallpaper64.exe", "wallpaper32.exe"]
            .iter()
            .any(|engine| name.eq_ignore_ascii_case(engine))
    })
}

/// The number of every running program.
fn processes() -> Option<HashSet<u32>> {
    use windows::Win32::System::ProcessStatus::K32EnumProcesses;
    let mut ids = vec![0_u32; 1024];
    loop {
        let size = size_of_val(ids.as_slice()) as u32;
        let mut filled = 0;
        // SAFETY: The buffer's size in bytes goes with it.
        unsafe { K32EnumProcesses(ids.as_mut_ptr(), size, &mut filled) }
            .ok()
            .ok()?;
        if filled < size {
            ids.truncate(filled as usize / size_of::<u32>());
            return Some(ids.into_iter().collect());
        }
        // There may be more than fit.
        ids.resize(ids.len() * 2, 0);
    }
}

/// The full path of a running program.
fn process_path(id: u32) -> Option<PathBuf> {
    use windows::{
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        core::PWSTR,
    };
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: The process handle is closed before returning; the buffer's
    // size goes with it.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let asked = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        asked.ok()?;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..len as usize],
    )))
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    // The file may grow after metadata() above; enforce the limit on the
    // bytes actually read as well.
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}

/// The wallpaper files the user sees, the likeliest first: Wallpaper
/// Engine's, the animated one the shell plays (`live`, empty for none), then
/// Windows' own.
#[must_use]
pub fn visible(live: &str) -> Vec<PathBuf> {
    let live = (!live.is_empty()).then(|| PathBuf::from(live));
    [engine(), live, current()].into_iter().flatten().collect()
}

/// The image scaled to fit `side`×`side`; a video's is the one Explorer
/// shows for it. Requires COM on the thread.
#[must_use]
pub fn thumbnail(path: &Path, side: u32) -> Option<IconImage> {
    if media(path) == Some(Media::Video) {
        return crate::icons::file_thumbnail(path, side);
    }
    crate::imagery::decode(&read_limited(path)?, side, 200_000_000)
}

/// A small picture of the file for a list: the one Explorer keeps, if it can
/// give it (it does not read a whole 4K photo, nor download one that is only
/// in OneDrive), else the image itself. Requires COM on the thread.
#[must_use]
pub fn preview(path: &Path, side: u32) -> Option<IconImage> {
    crate::icons::file_thumbnail(path, side).or_else(|| thumbnail(path, side))
}

/// The image scaled to fit `side`×`side` (up to 8192), for showing it full
/// screen. Requires COM on the thread.
#[must_use]
pub fn full(path: &Path, side: u32) -> Option<IconImage> {
    if media(path) == Some(Media::Video) {
        return crate::icons::file_thumbnail(path, side.min(1920));
    }
    crate::imagery::decode_large(&read_limited(path)?, side, 200_000_000)
}

/// The image's pixels as 0xRRGGBB, scaled to fit 128×128, for picking the
/// Material You source colour. Requires COM on the thread.
#[must_use]
pub fn pixels(path: &Path) -> Option<Vec<u32>> {
    thumbnail(path, 128).map(|image| pixels_of(&image))
}

/// The image's pixels as 0xRRGGBB, unscaling premultiplied alpha.
#[must_use]
pub fn pixels_of(image: &IconImage) -> Vec<u32> {
    image
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 0)
        .map(|px| {
            // Undo premultiplication for partly transparent images.
            let a = u32::from(px[3]);
            let un = |c: u8| (u32::from(c) * 255 / a).min(255);
            (un(px[2]) << 16) | (un(px[1]) << 8) | un(px[0])
        })
        .collect()
}

/// The screen's picture of `rect` (screen pixels) as it is, every pixel.
#[must_use]
pub fn snapshot(rect: windows::Win32::Foundation::RECT) -> Option<IconImage> {
    let side = (rect.right - rect.left).max(rect.bottom - rect.top);
    capture(rect, u32::try_from(side).ok()?)
}

/// The screen's picture of `rect` (screen pixels), scaled to `side`×`side`:
/// colours that match what is shown when a wallpaper program draws its own
/// wallpaper instead of setting Windows'.
#[must_use]
pub fn capture(rect: windows::Win32::Foundation::RECT, side: u32) -> Option<IconImage> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, HGDIOBJ, ReleaseDC, SRCCOPY,
        SelectObject, SetStretchBltMode, StretchBlt,
    };
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 || side == 0 {
        return None;
    }
    // Keep the screen's aspect: the glass draws the image over the whole
    // rect, so a square capture would be stretched and shifted there.
    let scale = side as f64 / w.max(h) as f64;
    let dw = ((w as f64) * scale).round().max(1.0) as i32;
    let dh = ((h as f64) * scale).round().max(1.0) as i32;
    // SAFETY: every GDI object made here is released before returning, and
    // the pixels are copied out of the DIB section while it is alive.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: dw,
                // Negative: rows top to bottom.
                biHeight: -dh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let section = CreateDIBSection(
            Some(screen),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        );
        let mut image = None;
        if let Ok(section) = section
            && !bits.is_null()
        {
            let old = SelectObject(memory, HGDIOBJ(section.0));
            SetStretchBltMode(memory, HALFTONE);
            if StretchBlt(
                memory,
                0,
                0,
                dw,
                dh,
                Some(screen),
                rect.left,
                rect.top,
                w,
                h,
                SRCCOPY | CAPTUREBLT,
            )
            .as_bool()
            {
                let len = (dw * dh * 4) as usize;
                let mut bgra = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                // GDI leaves alpha undefined; the screen is opaque.
                for px in bgra.as_chunks_mut::<4>().0 {
                    px[3] = 255;
                }
                image = Some(IconImage {
                    width: dw as u32,
                    height: dh as u32,
                    bgra,
                });
            }
            SelectObject(memory, old);
            let _ = DeleteObject(HGDIOBJ(section.0));
        }
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(None, screen);
        image
    }
}

/// The average colour (0-1) the screen shows at these places; `None` when
/// all of them are off it.
#[must_use]
pub fn colour_at(places: &[(i32, i32)]) -> Option<[f32; 3]> {
    use windows::Win32::Graphics::Gdi::{CLR_INVALID, GetDC, GetPixel, ReleaseDC};
    let mut sum = [0.0f32; 3];
    let mut seen = 0.0f32;
    // SAFETY: The screen's own DC, only read and given back.
    unsafe {
        let screen = GetDC(None);
        for &(x, y) in places {
            let colour = GetPixel(screen, x, y).0;
            if colour == CLR_INVALID {
                continue;
            }
            for (n, total) in sum.iter_mut().enumerate() {
                *total += ((colour >> (8 * n)) & 0xff) as f32 / 255.0;
            }
            seen += 1.0;
        }
        let _ = ReleaseDC(None, screen);
    }
    (seen > 0.0).then(|| sum.map(|total| total / seen))
}

/// Sets `path` as the wallpaper of every monitor. Requires COM.
pub fn set(path: &Path) -> windows::core::Result<()> {
    // SAFETY: Documented shell object; the path outlives the call.
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        desktop.SetWallpaper(PCWSTR::null(), &HSTRING::from(path.as_os_str()))
    }
}

/// Where the wallpapers the gallery lists come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    /// The folder chosen in the settings.
    Chosen(PathBuf),
    /// The folder chosen in the settings is not there (moved, a drive out).
    Missing(PathBuf),
    /// None chosen: `Wallpapers` in the user's pictures, or the pictures.
    Pictures(PathBuf),
    /// None chosen, and no pictures folder either.
    None,
}

impl Folder {
    /// The folder to read, if there is one.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Chosen(path) | Self::Pictures(path) => Some(path),
            Self::Missing(_) | Self::None => None,
        }
    }
}

/// The folder the gallery lists, as `configured` in the settings.
#[must_use]
pub fn folder(configured: &str) -> Folder {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        return if path.is_dir() {
            Folder::Chosen(path)
        } else {
            Folder::Missing(path)
        };
    }
    let Some(pictures) = pictures() else {
        return Folder::None;
    };
    let wallpapers = pictures.join("Wallpapers");
    Folder::Pictures(if wallpapers.is_dir() {
        wallpapers
    } else {
        pictures
    })
}

/// The user's pictures folder, wherever Windows or OneDrive keeps it.
fn pictures() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: A read-only query; the returned string is freed once read.
    let path = unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        PathBuf::from(path?)
    };
    path.is_dir().then_some(path)
}

/// The wallpapers (pictures, GIFs and videos) directly inside `folder`,
/// sorted by name.
#[must_use]
pub fn list(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| media(path).is_some())
        .collect();
    files.sort_by_cached_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
    });
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_programs_are_found_by_name() {
        let me = std::process::id();
        assert!(processes().is_some_and(|all| all.contains(&me)));
        let path = process_path(me);
        assert_eq!(path, std::env::current_exe().ok());
        assert!(path.is_some_and(|path| !is_engine(&path)));
        assert!(is_engine(Path::new(
            r"C:\Steam\wallpaper_engine\Wallpaper64.exe"
        )));
    }

    #[test]
    fn files_are_told_apart_by_what_shows_them() {
        assert_eq!(media(Path::new("C:/w/a.JPG")), Some(Media::Image));
        assert_eq!(media(Path::new("C:/w/a.gif")), Some(Media::Gif));
        assert_eq!(media(Path::new("C:/w/a.Mp4")), Some(Media::Video));
        assert_eq!(media(Path::new("C:/w/a.txt")), None);
        assert_eq!(media(Path::new("C:/w/noext")), None);
        assert!(Media::Gif.moves() && Media::Video.moves() && !Media::Image.moves());
    }

    #[test]
    fn the_folder_says_whether_it_was_chosen_and_lists_every_kind() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("norbanner-walls-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        for name in ["b.png", "A.mp4", "c.gif", "notes.txt"] {
            std::fs::write(dir.join(name), b"x")?;
        }
        let chosen = folder(&format!("  {} ", dir.display()));
        let names: Vec<_> = list(&dir)
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(chosen, Folder::Chosen(dir.clone()));
        assert_eq!(names, ["A.mp4", "b.png", "c.gif"]);
        let gone = folder(&dir.to_string_lossy());
        assert_eq!(gone, Folder::Missing(dir));
        assert_eq!(gone.path(), None);
        Ok(())
    }

    #[test]
    fn an_engine_without_a_wallpaper_owns_nothing() {
        let config = |selected: serde_json::Value| {
            serde_json::json!({ "someone": { "general": { "wallpaperconfig": {
                "selectedwallpapers": selected } } } })
        };
        assert!(!engine_shows(&config(serde_json::json!({}))));
        assert!(!engine_shows(&config(
            serde_json::json!({ "Monitor0": { "file": "" } })
        )));
        assert!(engine_shows(&config(
            serde_json::json!({ "Monitor1": { "file": "C:/w/scene.pkg" } })
        )));
        // Another version's settings: unknown, so it keeps its priority.
        assert!(engine_shows(&serde_json::json!({ "someone": {} })));
    }

    #[test]
    fn the_engine_wallpaper_prefers_a_decodable_file() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("norbanner-we-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let result = (|| -> std::io::Result<()> {
            let config = |file: &Path| {
                serde_json::json!({
                    "someone": {
                        "general": {
                            "wallpaperconfig": {
                                "selectedwallpapers": { "Monitor0": { "file": file.to_string_lossy() } }
                            }
                        }
                    }
                })
            };
            // An image wallpaper is used as it is.
            let image = dir.join("wallpaper.png");
            std::fs::write(&image, b"png")?;
            assert_eq!(engine_current(&config(&image)), Some(image.clone()));
            // A scene has no image: its project's preview is used.
            let scene = dir.join("scene.pkg");
            let preview = dir.join("preview.jpg");
            std::fs::write(&scene, b"pkg")?;
            std::fs::write(&preview, b"jpg")?;
            assert_eq!(engine_current(&config(&scene)), Some(preview.clone()));
            // Nothing to decode: nothing.
            std::fs::remove_file(&preview)?;
            assert_eq!(engine_current(&config(&scene)), None);
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&dir);
        result
    }
}
