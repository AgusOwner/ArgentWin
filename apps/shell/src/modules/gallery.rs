//! The launcher's wallpaper gallery (`>wallpaper `): the pictures, GIFs and
//! videos of the wallpapers folder as a grid of cards, the arrows and the
//! wheel moving through all of them. Pictures are read as their rows come
//! near and let go once they are far, so a folder of hundreds costs no more
//! than one of ten.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use argentwin_config::{Config, GalleryStyle};
use argentwin_core::{fuzzy, geom::Rect};
use argentwin_shell::{
    icons::IconImage,
    wallpaper::{self, Folder, Media, media},
};

use super::launcher::{Item, Kind, LauncherState};
use crate::{
    actions::Action,
    icons,
    render::paint::{TextStyle, forget_image},
    state,
    strings::{text, word},
    ui::Ui,
};

pub const COLUMNS: usize = 4;
pub const ROWS: usize = 3;
const SHOWN: usize = COLUMNS * ROWS;
/// Rows over and under the ones shown whose pictures are read ahead.
const AHEAD: usize = 2;
/// Rows past which pictures are let go.
const KEPT: usize = 6;

/// A card's picture.
enum Thumb {
    Loading,
    Ready(Arc<IconImage>),
    Failed,
}

pub struct Gallery {
    /// Where the wallpapers come from, and the setting it was read from.
    pub folder: Folder,
    configured: String,
    files: Vec<PathBuf>,
    /// The wallpaper on the desktop now, marked in the grid.
    pub current: Option<PathBuf>,
    /// An animated wallpaper plays: setting a picture takes it off.
    live: bool,
    thumbs: HashMap<PathBuf, Thumb>,
    selected_changed: Option<Instant>,
}

impl Drop for Gallery {
    fn drop(&mut self) {
        for path in self.thumbs.keys() {
            forget_image(thumb_key(path));
        }
    }
}

fn thumb_key(path: &Path) -> u64 {
    state::image_key(&format!("wallpaper-preview:{}", path.display()))
}

fn same_file(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

impl Gallery {
    /// Lists the wallpapers folder of `config`.
    pub fn open(config: &Config) -> Self {
        let folder = wallpaper::folder(&config.paths.wallpaper_dir);
        let files = folder.path().map(wallpaper::list).unwrap_or_default();
        let live = &config.desktop.live_wallpaper;
        Self {
            folder,
            configured: config.paths.wallpaper_dir.clone(),
            files,
            current: if live.is_empty() {
                wallpaper::current()
            } else {
                Some(PathBuf::from(live))
            },
            live: !live.is_empty(),
            thumbs: HashMap::new(),
            selected_changed: None,
        }
    }

    /// Whether it was listed from the folder `config` names now.
    pub fn is_of(&self, config: &Config) -> bool {
        self.configured == config.paths.wallpaper_dir
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// `path` is on the desktop now.
    pub fn applied(&mut self, path: &Path) {
        self.live = media(path).is_some_and(Media::moves);
        self.current = Some(path.to_path_buf());
    }

    /// The wallpapers whose name matches `filter`; without any in the
    /// folder, what to do about it.
    pub fn items(&self, filter: &str) -> Vec<Item> {
        if self.files.is_empty() {
            return vec![Item {
                kind: Kind::Run(Action::ChooseWallpaperFolder),
                title: word("wall_choose_folder").into(),
                subtitle: self.notice().unwrap_or_default(),
                glyph: icons::FOLDER,
                tag: "",
                group: 0,
            }];
        }
        let query = fuzzy::fold(filter.trim());
        self.files
            .iter()
            .filter_map(|path| {
                let name = path.file_stem()?.to_string_lossy().to_string();
                fuzzy::score(&query, &fuzzy::fold(&name))?;
                Some(Item {
                    kind: Kind::Run(Action::SetWallpaper(path.clone())),
                    title: name,
                    subtitle: String::new(),
                    glyph: icons::IMAGE,
                    tag: "",
                    group: 0,
                })
            })
            .collect()
    }

    /// Where among `items` the wallpaper set now is.
    pub fn current_index(&self, items: &[Item]) -> Option<usize> {
        let current = self.current.as_deref()?;
        items
            .iter()
            .position(|item| path_of(item).is_some_and(|path| same_file(path, current)))
    }

    /// What is wrong with the folder, if something is.
    fn notice(&self) -> Option<String> {
        match &self.folder {
            Folder::Missing(path) => {
                Some(word("wall_folder_missing").replace("{}", &path.to_string_lossy()))
            }
            Folder::None => Some(word("wall_folder_unset").into()),
            Folder::Chosen(path) | Folder::Pictures(path) if self.files.is_empty() => {
                Some(word("wall_folder_empty").replace("{}", &path.to_string_lossy()))
            }
            Folder::Pictures(_) => Some(word("wall_folder_unset").into()),
            Folder::Chosen(_) => None,
        }
    }

    /// The pictures to read now: those of the rows shown and the next ones,
    /// nearest first; they are marked as loading, and the far ones let go.
    /// None while the last ones asked for are still being read.
    pub fn wanted(&mut self, items: &[Item], first: usize) -> Vec<PathBuf> {
        let keep = first.saturating_sub(KEPT * COLUMNS)..first + SHOWN + KEPT * COLUMNS;
        if self.thumbs.len() > keep.len() {
            let near: std::collections::HashSet<&Path> = items
                .iter()
                .skip(keep.start)
                .take(keep.len())
                .filter_map(path_of)
                .collect();
            self.thumbs.retain(|path, _| {
                let keep = near.contains(path.as_path());
                if !keep {
                    forget_image(thumb_key(path));
                }
                keep
            });
        }
        if self.thumbs.values().any(|t| matches!(t, Thumb::Loading)) {
            return Vec::new();
        }
        let from = first.saturating_sub(AHEAD * COLUMNS);
        let shown = first..first + SHOWN + AHEAD * COLUMNS;
        let wanted: Vec<PathBuf> = shown
            .chain(from..first)
            .filter_map(|index| items.get(index).and_then(path_of))
            .filter(|path| !self.thumbs.contains_key(*path))
            // A row at a time, so scrolling on is followed at once.
            .take(COLUMNS * 2)
            .map(Path::to_path_buf)
            .collect();
        for path in &wanted {
            self.thumbs.insert(path.clone(), Thumb::Loading);
        }
        wanted
    }

    /// A picture asked for with [`Self::wanted`]; one let go since is
    /// dropped.
    pub fn arrived(&mut self, path: &Path, image: Option<IconImage>) {
        if let Some(thumb) = self.thumbs.get_mut(path) {
            *thumb = image.map_or(Thumb::Failed, |image| Thumb::Ready(Arc::new(image)));
        }
    }

    /// The selection moved: the card grows again.
    pub fn touched(&mut self) {
        self.selected_changed = Some(Instant::now());
    }

    /// Whether the selected card is still growing.
    pub fn moving(&self, now: Instant) -> bool {
        self.selected_changed
            .is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() < 0.25)
    }

    /// How much larger and higher the selected card shows.
    fn emphasis(&self, now: Instant, style: GalleryStyle, animation: bool) -> (f32, f32) {
        let (scale, lift) = match style {
            GalleryStyle::Minimal => (0.02, 0.0),
            GalleryStyle::Cinematic => (0.07, 3.0),
            GalleryStyle::Neon => (0.08, 2.0),
        };
        let t = match self.selected_changed {
            Some(changed) if animation => {
                let elapsed = now.saturating_duration_since(changed).as_secs_f32();
                1.0 - (1.0 - (elapsed / 0.2).clamp(0.0, 1.0)).powi(3)
            }
            _ => 1.0,
        };
        (1.0 + scale * t, lift * t)
    }
}

fn path_of(item: &Item) -> Option<&Path> {
    match &item.kind {
        Kind::Run(Action::SetWallpaper(path)) => Some(path),
        _ => None,
    }
}

/// The gallery's height for a launcher whose sizes are `d` times the
/// designed ones, without the search field and the strip.
pub fn height(d: f32) -> f32 {
    (HEADER + ROWS as f32 * (CARD_H + GAP)) * d
}

const HEADER: f32 = 34.0;
const CARD_H: f32 = 112.0;
const GAP: f32 = 10.0;

pub fn draw(ui: &mut Ui, area: Rect, d: f32, launcher: &LauncherState, gallery: &Gallery) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.scroll(area, Action::LauncherSelect(usize::MAX));
    let selected = launcher.items.get(launcher.selected).and_then(path_of);
    header(
        ui,
        Rect::new(area.x, area.y, area.w, (HEADER - 6.0) * d),
        d,
        launcher,
        gallery,
        selected,
    );
    let grid = Rect::new(area.x, area.y + HEADER * d, area.w, area.h - HEADER * d);
    if launcher.items.is_empty() {
        ui.p.text(
            text().no_results,
            Rect::new(grid.x, grid.y, grid.w, 44.0 * d),
            TextStyle::new(t.font.smaller).center(),
            pal.on_surface_variant,
        );
        return;
    }
    let gap = GAP * d;
    // Room on the right for the scroll mark.
    let card_w = (grid.w - 10.0 * d - gap * (COLUMNS - 1) as f32) / COLUMNS as f32;
    let card_h = CARD_H * d;
    let first = launcher.first;
    let mut chosen = None;
    for (place, index) in (first..launcher.items.len()).take(SHOWN).enumerate() {
        let card = Rect::new(
            grid.x + (place % COLUMNS) as f32 * (card_w + gap),
            grid.y + (place / COLUMNS) as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        ui.click(card, Action::LauncherRun(index));
        if index == launcher.selected {
            // Last, over its neighbours: it grows past its place.
            chosen = Some((card, index));
        } else {
            draw_card(ui, card, d, gallery, &launcher.items[index], false);
        }
    }
    if let Some((card, index)) = chosen {
        draw_card(ui, card, d, gallery, &launcher.items[index], true);
    }
    super::launcher::scroll_mark(
        ui,
        grid,
        first / COLUMNS,
        ROWS,
        launcher.items.len().div_ceil(COLUMNS),
    );
}

/// What applying the selection does (or the folder it is in), how many
/// there are, and the button to choose another folder.
fn header(
    ui: &mut Ui,
    r: Rect,
    d: f32,
    launcher: &LauncherState,
    gallery: &Gallery,
    selected: Option<&Path>,
) {
    let t = *ui.t;
    let pal = *ui.pal;
    let style = TextStyle::new(t.font.small).weight(600.0);
    // The folder button.
    let label = word("wall_choose_folder");
    let (lw, _) = ui.p.measure(label, style);
    let button = Rect::new(r.right() - lw - 40.0 * d, r.y, lw + 40.0 * d, r.h);
    ui.p.rect(button, r.h / 2.0, pal.primary.with_alpha(0.14));
    ui.button(
        button,
        r.h / 2.0,
        pal.primary,
        Action::ChooseWallpaperFolder,
    );
    ui.p.icon(
        icons::FOLDER,
        button.x + 16.0 * d,
        button.center().1,
        16.0 * d,
        1.0,
        pal.primary,
    );
    ui.p.text(
        label,
        Rect::new(button.x + 28.0 * d, button.y, lw + 8.0 * d, button.h),
        style,
        pal.primary,
    );
    let count = format!(
        "{} / {}",
        (launcher.selected + 1).min(launcher.items.len()),
        launcher.items.len()
    );
    let (cw, _) = ui.p.measure(&count, style);
    let count_r = Rect::new(button.x - cw - 14.0 * d, r.y, cw + 6.0 * d, r.h);
    ui.p.text(&count, count_r, style, pal.on_surface_variant);
    // What the user should know, the most pressing first.
    let moves = selected.and_then(media).is_some_and(Media::moves);
    let (note, ink) = if ui.state.engine {
        (word("wall_engine").to_string(), pal.error)
    } else if moves && !ui.config.desktop.enabled {
        (word("wall_needs_desktop").to_string(), pal.error)
    } else if let Some(problem) = gallery.notice() {
        (problem, pal.tertiary)
    } else if gallery.live && selected.is_some() && !moves {
        (word("wall_takes_live_off").to_string(), pal.tertiary)
    } else if moves {
        (word("wall_plays").to_string(), pal.on_surface_variant)
    } else {
        let name = gallery
            .folder
            .path()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (name, pal.on_surface)
    };
    ui.p.text(
        &note,
        Rect::new(r.x + 2.0 * d, r.y, count_r.x - r.x - 12.0 * d, r.h),
        style,
        ink,
    );
}

fn draw_card(ui: &mut Ui, card: Rect, d: f32, gallery: &Gallery, item: &Item, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let radius = t.rounding.small;
    let style = ui.config.launcher.gallery_style;
    let hovered = ui.hovered(card);
    let (scale, lift) = if selected {
        gallery.emphasis(ui.now, style, ui.config.launcher.gallery_animation)
    } else {
        (1.0, 0.0)
    };
    let card = Rect::new(
        card.center().0 - card.w * scale / 2.0,
        card.center().1 - card.h * scale / 2.0 - lift * d,
        card.w * scale,
        card.h * scale,
    );
    if selected {
        let glow = match style {
            GalleryStyle::Minimal => None,
            GalleryStyle::Cinematic => Some((0.24, 7.0)),
            GalleryStyle::Neon => Some((0.5, 12.0)),
        };
        if let Some((alpha, reach)) = glow {
            ui.p.glow(card, radius, pal.primary.with_alpha(alpha), reach * d);
        }
        ui.p.rect(card, radius, pal.surface_container_high);
    }
    ui.p.rect(
        card,
        radius,
        if selected {
            pal.primary.with_alpha(0.3)
        } else if hovered {
            pal.surface_container_highest.fade(0.72)
        } else {
            pal.surface_container_high.fade(0.48)
        },
    );
    if selected {
        ui.p.outline(card, radius, 1.5 * d, pal.primary);
    }
    let pad = 6.0 * d;
    let name_h = 22.0 * d;
    let picture = Rect::new(
        card.x + pad,
        card.y + pad,
        card.w - pad * 2.0,
        card.h - pad - name_h,
    );
    let path = path_of(item);
    match path.and_then(|path| gallery.thumbs.get(path).map(|thumb| (path, thumb))) {
        Some((path, Thumb::Ready(image))) => {
            ui.p.image(thumb_key(path), image, picture, radius * 0.7);
        }
        found => {
            ui.p.rect(picture, radius * 0.7, pal.on_surface.with_alpha(0.05));
            let failed = matches!(found, Some((_, Thumb::Failed)));
            let (cx, cy) = picture.center();
            ui.p.icon(
                if failed { icons::ERROR } else { icons::IMAGE },
                cx,
                cy,
                picture.h * 0.35,
                1.0,
                pal.on_surface_variant.fade(0.6),
            );
        }
    }
    // What it is (it plays) and whether it is the one set now.
    let mut x = picture.right() - 4.0 * d;
    let side = 20.0 * d;
    let mut mark = |ui: &mut Ui, glyph: char, back, ink| {
        let r = Rect::new(x - side, picture.y + 4.0 * d, side, side);
        ui.p.rect(r, side / 2.0, back);
        ui.p.icon(glyph, r.center().0, r.center().1, side * 0.66, 1.0, ink);
        x -= side + 4.0 * d;
    };
    if let (Some(path), Some(current)) = (path, gallery.current.as_deref())
        && same_file(path, current)
    {
        mark(ui, icons::CHECK, pal.primary, pal.on_primary);
    }
    if path.and_then(media).is_some_and(Media::moves) {
        mark(
            ui,
            icons::PLAY_ARROW,
            pal.surface_container.fade(0.85),
            pal.on_surface,
        );
    }
    ui.p.text(
        &item.title,
        Rect::new(
            card.x + pad,
            card.bottom() - name_h,
            card.w - pad * 2.0,
            name_h,
        ),
        TextStyle::new(t.font.small)
            .center()
            .weight(if selected { 600.0 } else { 500.0 }),
        pal.on_surface,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gallery(count: usize) -> (Gallery, Vec<Item>) {
        let gallery = Gallery {
            folder: Folder::Chosen(PathBuf::from("C:/walls")),
            configured: "C:/walls".into(),
            files: (0..count)
                .map(|i| PathBuf::from(format!("C:/walls/wall-{i:03}.jpg")))
                .collect(),
            current: None,
            live: false,
            thumbs: HashMap::new(),
            selected_changed: None,
        };
        let items = gallery.items("");
        (gallery, items)
    }

    fn pixel() -> Option<IconImage> {
        Some(IconImage {
            width: 1,
            height: 1,
            bgra: vec![0, 0, 0, 255],
        })
    }

    #[test]
    fn pictures_are_read_near_the_rows_shown_and_let_go_far_from_them() {
        let (mut gallery, items) = gallery(200);
        let first = gallery.wanted(&items, 0);
        assert_eq!(first[0], gallery.files[0]);
        // Nothing more until those are read.
        assert!(gallery.wanted(&items, 0).is_empty());
        for at in (0..200).step_by(COLUMNS) {
            loop {
                for path in first.iter().chain(&gallery.files.clone()) {
                    if matches!(gallery.thumbs.get(path), Some(Thumb::Loading)) {
                        gallery.arrived(path, pixel());
                    }
                }
                if gallery.wanted(&items, at).is_empty() {
                    break;
                }
            }
            let shown = &gallery.files[at..(at + SHOWN).min(200)];
            assert!(
                shown
                    .iter()
                    .all(|p| matches!(gallery.thumbs.get(p), Some(Thumb::Ready(_))))
            );
            assert!(gallery.thumbs.len() <= SHOWN + 2 * KEPT * COLUMNS);
        }
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_not_asked_for_again() {
        let (mut gallery, items) = gallery(1);
        for path in gallery.wanted(&items, 0) {
            gallery.arrived(&path, None);
        }
        assert!(gallery.wanted(&items, 0).is_empty());
    }

    #[test]
    fn the_wallpaper_set_now_is_found_whatever_the_case() {
        let (mut gallery, items) = gallery(5);
        gallery.applied(Path::new("c:/WALLS/wall-003.JPG"));
        assert_eq!(gallery.current_index(&items), Some(3));
        assert!(!gallery.live);
        gallery.applied(Path::new("C:/walls/sea.mp4"));
        assert!(gallery.live);
    }

    #[test]
    fn an_empty_or_missing_folder_offers_to_choose_one() {
        let (mut gallery, _) = gallery(0);
        for folder in [
            Folder::Chosen(PathBuf::from("C:/walls")),
            Folder::Missing(PathBuf::from("D:/gone")),
            Folder::None,
        ] {
            gallery.folder = folder;
            let items = gallery.items("");
            assert_eq!(items[0].kind, Kind::Run(Action::ChooseWallpaperFolder));
            assert!(!items[0].subtitle.is_empty());
        }
    }
}
