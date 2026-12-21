//! What is on the desktop. One wallpaper shows at a time: Wallpaper
//! Engine's while it has one, else the animated one (a GIF or a video the
//! shell plays), else the picture set in Windows. Setting one takes the
//! other off, and a notice says what was replaced or why it could not be.

use std::{
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use norbanner_shell::wallpaper::{self, Media, media};
use windows::Win32::{
    Foundation::HWND,
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
};

use super::{App, Work, wake};
use crate::{
    live_wallpaper::Live,
    modules::{
        launcher::Status,
        notice::{Kind, Notice},
    },
    strings::word,
};

/// How long the animated wallpaper waits for the picture that replaces it
/// to be read, so nothing else shows in between.
const HANDOVER: Duration = Duration::from_secs(3);

impl App {
    /// Says what happened: in the launcher while it is open, and in a notice
    /// when it is not or there is more to say.
    pub(super) fn tell(&mut self, kind: Kind, title: &str, body: &str) {
        let open = self.screens.iter().any(|s| s.launcher.wanted);
        if open {
            self.launcher.set_status(match kind {
                Kind::Failed => Status::Failed(title.into()),
                Kind::Done | Kind::Info => Status::Done(title.into()),
            });
        } else {
            // What was being done is over: the launcher must not open on it.
            self.launcher.status = None;
        }
        if !open || !body.is_empty() {
            self.state.notice = Some(Notice {
                kind,
                title: title.into(),
                body: body.into(),
                at: Instant::now(),
            });
        }
        self.mark_all_dirty();
    }

    /// Opens the launcher with `command` typed after its prefix.
    pub(super) fn open_launcher_at(&mut self, command: &str) {
        if !self.config.launcher.enabled {
            return;
        }
        if !self.screens.iter().any(|s| s.launcher.wanted)
            && let Some(i) = self.pointer_screen()
        {
            self.open_keyboard_drawer(i, true);
        }
        self.launcher.clear();
        self.launcher.query = format!("{}{command}", self.config.launcher.action_prefix);
        self.refresh_launcher();
    }

    /// The launcher's rows again, and the pictures they need.
    pub(super) fn refresh_launcher(&mut self) {
        self.launcher.refresh(&self.state.apps, &self.config);
        self.request_wall_thumbs();
        self.request_visible_icons();
        self.mark_all_dirty();
    }

    /// Reads the pictures of the wallpapers near the ones shown, on a
    /// worker, a few at a time.
    pub(super) fn request_wall_thumbs(&mut self) {
        let Some(gallery) = &mut self.launcher.gallery else {
            return;
        };
        let wanted = gallery.wanted(&self.launcher.items, self.launcher.first);
        if wanted.is_empty() {
            return;
        }
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("wallpaper-thumbs".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                for path in wanted {
                    let image = wallpaper::preview(&path, 320);
                    let _ = tx.send(Work::WallThumb(path, image));
                    wake(control);
                }
            });
    }

    /// The file the colours and the glass are made from: the picture being
    /// set, else what is seen.
    pub(super) fn wallpaper_files(&self) -> impl FnOnce() -> Vec<PathBuf> + Send + 'static {
        let setting = self.wall_setting.clone();
        let live = self.live_path().to_string();
        move || setting.map_or_else(|| wallpaper::visible(&live), |path| vec![path])
    }

    /// Whether the colours and the glass come from a picture of the screen:
    /// a wallpaper program draws what no file has.
    pub(super) fn samples_screen(&self) -> bool {
        self.config.desktop.sample_screen
            && !self.config.desktop.wallpaper
            && self.wall_setting.is_none()
            && self.live_path().is_empty()
    }

    /// The animated wallpaper, if one can show: it needs Norbanner's
    /// desktop.
    fn live_path(&self) -> &str {
        if self.config.desktop.enabled {
            &self.config.desktop.live_wallpaper
        } else {
            ""
        }
    }

    /// Puts `path` on the desktop: a picture through Windows, a GIF or a
    /// video played by the shell.
    pub(super) fn set_wallpaper(&mut self, path: PathBuf) {
        let failed = word("wall_failed");
        let Some(kind) = media(&path) else {
            return self.tell(Kind::Failed, failed, word("wall_unsupported_body"));
        };
        if !path.is_file() {
            return self.tell(Kind::Failed, failed, word("wall_missing_body"));
        }
        if wallpaper::engine_showing().is_some() {
            return self.tell(Kind::Failed, word("wall_engine"), word("wall_engine_body"));
        }
        if kind.moves() && self.config.desktop.enabled {
            return self.play_wallpaper(&path);
        }
        if kind == Media::Video {
            return self.tell(Kind::Failed, failed, word("wall_needs_desktop"));
        }
        self.launcher
            .set_status(Status::Working(word("wall_applying").into()));
        // Windows takes its time: the new picture is already being read for
        // the desktop meanwhile.
        self.wall_setting = Some(path.clone());
        self.read_wallpaper();
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("set-wallpaper".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let result = wallpaper::set(&path);
                if let Err(error) = &result {
                    norbanner_shell::log::line(&format!("could not set the wallpaper: {error}"));
                }
                let _ = tx.send(Work::WallpaperSet(path, result.is_ok()));
                wake(control);
            });
    }

    /// Windows answered: the picture is set, and an animated wallpaper
    /// makes way for it.
    pub(super) fn wallpaper_set(&mut self, path: &Path, ok: bool) {
        if self.wall_setting.as_deref() != Some(path) {
            // Another one was chosen since.
            return;
        }
        self.wall_setting = None;
        if !ok {
            self.read_wallpaper();
            return self.tell(Kind::Failed, word("wall_failed"), "");
        }
        self.wallpaper_stamp = super::wallpaper_stamp();
        if let Some(gallery) = &mut self.launcher.gallery {
            gallery.applied(path);
        }
        let live = !self.config.desktop.live_wallpaper.is_empty();
        if live {
            self.save_live(String::new());
        }
        self.tell(
            Kind::Done,
            word("wall_applied"),
            if live { word("wall_took_live_off") } else { "" },
        );
    }

    /// Plays a GIF or a video as the wallpaper.
    fn play_wallpaper(&mut self, path: &Path) {
        // A picture on its way to Windows loses to what was chosen last.
        self.wall_setting = None;
        let first = self.config.desktop.live_wallpaper.is_empty();
        self.save_live(path.to_string_lossy().into_owned());
        if let Some(gallery) = &mut self.launcher.gallery {
            gallery.applied(path);
        }
        // Its still shows, and gives the colours, until the first frame.
        self.read_wallpaper();
        self.sync_live();
        if !self.config.desktop.live_wallpaper.is_empty() {
            self.tell(
                Kind::Done,
                word("wall_live_on"),
                if first { word("wall_live_on_body") } else { "" },
            );
        }
    }

    /// Takes the animated wallpaper off: Windows' shows again.
    pub(super) fn stop_live_wallpaper(&mut self) {
        if self.config.desktop.live_wallpaper.is_empty() {
            return;
        }
        self.save_live(String::new());
        self.read_wallpaper();
        self.sync_live();
        self.tell(
            Kind::Done,
            word("wall_live_off"),
            word("wall_live_off_body"),
        );
    }

    /// The animated wallpaper cannot go on: says why, and Windows' comes
    /// back.
    fn live_failed(&mut self, why: &str) {
        self.live = None;
        self.state.live = false;
        self.save_live(String::new());
        self.read_wallpaper();
        self.tell(Kind::Failed, word("wall_live_failed"), word(why));
    }

    fn save_live(&mut self, path: String) {
        self.config.desktop.live_wallpaper.clone_from(&path);
        self.save_config(|c| c.desktop.live_wallpaper = path);
    }

    /// Asks for a GIF or a video and plays it.
    pub(super) fn pick_live_wallpaper(&mut self, owner: HWND) {
        if let Some(path) = crate::picker::animation(owner, word("live_wallpaper")) {
            self.set_wallpaper(PathBuf::from(path));
        }
    }

    /// Asks for the folder the gallery lists, and shows what is in it.
    pub(super) fn choose_wallpaper_folder(&mut self, owner: HWND) {
        let Some(path) = crate::picker::folder(owner, word("wall_choose_folder")) else {
            return;
        };
        self.config.paths.wallpaper_dir.clone_from(&path);
        self.save_config(|c| c.paths.wallpaper_dir.clone_from(&path));
        self.open_launcher_at("wallpaper ");
        self.launcher
            .set_status(Status::Done(word("wall_folder_set").into()));
    }

    /// The next wallpaper of the folder, after the last one round again.
    pub(super) fn next_wallpaper(&mut self) {
        let files = wallpaper::folder(&self.config.paths.wallpaper_dir)
            .path()
            .map(wallpaper::list)
            .unwrap_or_default();
        let now = self.wall_setting.clone().or_else(|| {
            if self.config.desktop.live_wallpaper.is_empty() {
                wallpaper::current()
            } else {
                Some(PathBuf::from(&self.config.desktop.live_wallpaper))
            }
        });
        match next_after(&files, now.as_deref()) {
            Some(path) => self.set_wallpaper(path.to_path_buf()),
            // Nothing to go to: the gallery says what is missing.
            None => self.open_launcher_at("wallpaper "),
        }
    }

    /// Starts, changes or stops the animated wallpaper to match the
    /// settings: never while Wallpaper Engine shows one, paused while every
    /// desktop is covered.
    pub(super) fn sync_live(&mut self) {
        let path = self.live_path().to_string();
        if path.is_empty() {
            // Until the picture that replaces it is read, it stays.
            let waits = self
                .wall_reading
                .is_some_and(|since| since.elapsed() < HANDOVER)
                && self.config.desktop.wallpaper;
            if !waits && self.live.take().is_some() {
                self.state.live = false;
                self.rest_soon();
                self.mark_desks_dirty();
            }
            return;
        }
        let want = !self.state.engine && !self.desks.is_empty();
        let same = self
            .live
            .as_ref()
            .is_some_and(|l| l.path() == Path::new(&path));
        if (!want || !same) && self.live.take().is_some() {
            self.state.live = false;
            self.rest_soon();
            self.mark_desks_dirty();
        }
        if !want {
            return;
        }
        if self.live.is_none() {
            let side = self
                .desks
                .iter()
                .map(|d| (d.rect.right - d.rect.left).max(d.rect.bottom - d.rect.top))
                .max()
                .unwrap_or(0);
            self.live = Live::open(&path, side.max(0) as u32, &self.gpu);
            if self.live.is_none() {
                let gone = !Path::new(&path).is_file();
                return self.live_failed(if gone {
                    "wall_live_gone_body"
                } else {
                    "wall_live_failed_body"
                });
            }
        }
        if self.live.as_ref().is_some_and(Live::failed) {
            return self.live_failed("wall_live_failed_body");
        }
        let covered = self.desks.iter().all(|d| d.covered && !d.raised());
        if let Some(live) = self.live.as_mut() {
            live.set_paused(covered);
            if live.sleep(Instant::now()) {
                self.rest_soon();
            }
        }
    }

    /// The animated wallpaper's newest frame, once for every layer. Whether
    /// the picture changed.
    pub(super) fn advance_live(&mut self, now: Instant) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let changed = live.advance(&self.gpu, now);
        self.state.live = live.shown();
        changed
    }
}

/// The file after `now` in `files`, round again after the last; the first
/// when `now` is not among them. `None` when there is no other.
fn next_after<'a>(files: &'a [PathBuf], now: Option<&Path>) -> Option<&'a Path> {
    let at = now.and_then(|now| {
        files
            .iter()
            .position(|f| f.as_os_str().eq_ignore_ascii_case(now.as_os_str()))
    });
    match at {
        Some(_) if files.len() < 2 => None,
        Some(at) => files.get((at + 1) % files.len()),
        None => files.first(),
    }
    .map(PathBuf::as_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_wallpaper_goes_round() {
        let files = ["C:/w/a.png", "C:/w/b.mp4", "C:/w/c.gif"].map(PathBuf::from);
        let next = |now: &str| next_after(&files, Some(Path::new(now)));
        assert_eq!(next("c:/W/A.png"), Some(files[1].as_path()));
        assert_eq!(next("C:/w/c.gif"), Some(files[0].as_path()));
        assert_eq!(next("C:/elsewhere.png"), Some(files[0].as_path()));
        assert_eq!(next_after(&files, None), Some(files[0].as_path()));
        assert_eq!(next_after(&files[..1], Some(&files[0])), None);
        assert_eq!(next_after(&[], None), None);
    }
}
