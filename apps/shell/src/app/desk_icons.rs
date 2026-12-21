//! The desktop's icons: where they go (as placed, or grouped in a box per
//! category), selecting several (a rectangle, Ctrl+click), moving them
//! together, sorting them and their menu.

use std::{
    path::{Path, PathBuf},
    time::Instant,
};

use norbanner_config::FenceSetting;
use norbanner_core::geom::Rect;
use norbanner_shell::desktop_items;
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::Input::KeyboardAndMouse::{GetDoubleClickTime, GetKeyState, VK_CONTROL},
};

use super::App;
use crate::{
    desktop::DesktopLayer,
    menu::Entry,
    modules::{
        categories::{DESK_GROUPS, DeskGroup, desk_group},
        widgets::{self, DeskIcon, Fence},
    },
    strings::word,
};

/// Desktop items held by the pointer.
#[derive(Clone, Debug)]
pub struct IconDrag {
    /// The item grabbed, and every item that moves with it.
    pub anchor: String,
    pub ids: Vec<String>,
    /// The layer they were picked on, and where.
    pub layer: usize,
    pub from: (f32, f32),
    /// It has moved far enough to be a drag rather than a click.
    pub moved: bool,
    /// When it became a drag (the drop places fade in from then).
    pub since: Option<Instant>,
}

/// A category box held by the pointer.
#[derive(Clone, Debug)]
pub struct FenceDrag {
    pub key: String,
    pub layer: usize,
    pub from: (f32, f32),
    pub start: Rect,
    pub moved: bool,
    /// Sizing it from the corner instead of moving it.
    pub resize: bool,
}

/// A selection rectangle: its layer, its corners, and what was selected
/// before it began.
pub type Band = (usize, (f32, f32), (f32, f32), Vec<String>);

/// What dragged items go into.
enum DropInto {
    Folder(PathBuf),
    Bin,
}

/// Space at the top of a category box for its title.
const FENCE_HEAD: f32 = 34.0;
const FENCE_PAD: f32 = 8.0;
const FENCE_GAP: f32 = 12.0;

fn ctrl_held() -> bool {
    // SAFETY: Reads the keyboard state of this thread.
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

impl App {
    fn grouped(&self) -> bool {
        self.config.desktop.arrange == "categories"
    }

    /// Where each item goes on the main screen, and the category boxes when
    /// they are grouped.
    pub(super) fn icon_layout(&self, desk: &DesktopLayer) -> (Vec<DeskIcon>, Vec<Fence>) {
        if !self.config.desktop.icons {
            return (Vec::new(), Vec::new());
        }
        let selected = |id: &str| self.desk_selected.iter().any(|s| s == id);
        if self.grouped() {
            return self.fence_layout(desk, &selected);
        }
        let work = self.icon_area(desk);
        let cell_size = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell_size.0).floor().max(1.0) as u32;
        let rows = (work.h / cell_size.1).floor().max(1.0) as u32;
        let blocked = self.widget_cells(desk, work, cols, rows);
        let saved: Vec<Option<(u32, u32)>> = self
            .desk_items
            .iter()
            .map(|item| {
                self.config
                    .desktop
                    .icon_cells
                    .get(&item.id.to_lowercase())
                    .map(|[c, r]| (*c, *r))
            })
            .collect();
        let cells = widgets::place_icons(cols, rows, &blocked, &saved);
        let icons = self
            .desk_items
            .iter()
            .zip(cells)
            .filter_map(|(item, cell)| {
                let (c, r) = cell?;
                Some(DeskIcon {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    rect: cell_rect(work, cell_size, c, r),
                    selected: selected(&item.id),
                    folder: item.kind == desktop_items::Kind::Folder,
                })
            })
            .collect();
        (icons, Vec::new())
    }

    /// Items grouped in a glass box per category, the boxes flowing down
    /// and across the screen around the widgets.
    fn fence_layout(
        &self,
        desk: &DesktopLayer,
        selected: &dyn Fn(&str) -> bool,
    ) -> (Vec<DeskIcon>, Vec<Fence>) {
        let work = self.icon_area(desk);
        let size = self.config.desktop.icon_size_px();
        let scale = widgets::icon_scale(size);
        let category_scale = widgets::category_scale(size);
        let cell = widgets::icon_cell(size);
        let fence_head = FENCE_HEAD * category_scale;
        let fence_pad = FENCE_PAD * category_scale;
        let fence_gap = FENCE_GAP * category_scale;
        let (bounds, safe) = self.widget_space(desk);
        let mut taken: Vec<Rect> = self
            .config
            .desktop
            .widgets
            .iter()
            .filter(|w| w.screen == 0)
            .map(|w| widgets::rect_of(w, bounds, safe))
            .collect();
        // Each group's members and box size.
        struct Group<'a> {
            group: DeskGroup,
            members: Vec<&'a desktop_items::DesktopItem>,
            cols: u32,
            size: (f32, f32),
            setting: FenceSetting,
            /// Drawn as its title only this frame.
            rolled: bool,
        }
        let groups: Vec<Group> = DESK_GROUPS
            .into_iter()
            .filter_map(|group| {
                let members: Vec<_> = self
                    .desk_items
                    .iter()
                    .filter(|item| desk_group(item, &self.config.desktop.icon_categories) == group)
                    .collect();
                if members.is_empty() {
                    return None;
                }
                let setting = self
                    .config
                    .desktop
                    .fences
                    .get(group.key())
                    .cloned()
                    .unwrap_or_default();
                let n = members.len();
                let cols = if setting.columns > 0 {
                    setting.columns.max(1)
                } else {
                    (match n {
                        1..=2 => n,
                        3..=6 => 2,
                        _ => 3,
                    }) as u32
                };
                let rows = n.div_ceil(cols as usize) as u32;
                let w = (cols as f32 * cell.0 + fence_pad * 2.0)
                    .max(150.0 * scale)
                    .max(120.0);
                // A box that auto-hides rolls up unless the pointer is over
                // it (its place in the last frame decides that).
                let hovered = desk.pointer.is_some_and(|(px, py)| {
                    desk.fences
                        .iter()
                        .any(|(key, r)| key == group.key() && r.contains(px, py))
                });
                let rolled = setting.collapsed || (setting.auto_hide && !hovered);
                // A full box stops at the screen and scrolls: the wheel over
                // it moves its rows.
                let max_h = (work.h - fence_pad * 2.0).max(fence_head + cell.1);
                // The user can stop a box at any number of rows (even with
                // room to spare): 0 fits the content.
                let shown_rows = if setting.rows > 0 { setting.rows } else { rows };
                let h = if rolled {
                    fence_head
                } else {
                    (fence_head + shown_rows as f32 * cell.1 + fence_pad).min(max_h)
                };
                Some(Group {
                    group,
                    members,
                    cols,
                    size: (w, h),
                    setting,
                    rolled,
                })
            })
            .collect();
        let mut rects: Vec<Option<Rect>> = vec![None; groups.len()];
        // Boxes the user placed keep their place (moved aside only if a
        // widget now sits there).
        for (n, g) in groups.iter().enumerate() {
            if g.setting.x < 0.0 || g.setting.y < 0.0 {
                continue;
            }
            let want = Rect::new(
                g.setting.x * bounds.w,
                g.setting.y * bounds.h,
                g.size.0,
                g.size.1,
            );
            let rect = widgets::free_spot(want, work, &taken).unwrap_or(want);
            taken.push(rect);
            rects[n] = Some(rect);
        }
        // The others flow down and across the screen around everything.
        let (mut x, mut y, mut column_w) = (work.x + fence_pad, work.y + fence_pad, 0.0_f32);
        for (n, g) in groups.iter().enumerate() {
            if rects[n].is_some() {
                continue;
            }
            let (w, h) = g.size;
            let mut spot = None;
            for _ in 0..400 {
                if y + h > work.bottom() - fence_pad && y > work.y + fence_pad {
                    x += column_w.max(w) + fence_gap;
                    y = work.y + fence_pad;
                    column_w = 0.0;
                }
                if x + w > work.right() {
                    break;
                }
                let candidate = Rect::new(x, y, w, h);
                if widgets::overlaps(candidate, &taken) {
                    y += widgets::GRID * 2.0 * scale;
                    continue;
                }
                spot = Some(candidate);
                break;
            }
            let rect = spot.unwrap_or_else(|| Rect::new(x.min(work.right() - w), y, w, h));
            y = rect.bottom() + fence_gap;
            column_w = column_w.max(w);
            taken.push(rect);
            rects[n] = Some(rect);
        }
        let mut icons = Vec::new();
        let mut fences = Vec::new();
        for (g, rect) in groups.iter().zip(rects) {
            let Some(rect) = rect else { continue };
            if !g.rolled {
                let view = Rect::new(
                    rect.x,
                    rect.y + fence_head,
                    rect.w,
                    (rect.h - fence_head - fence_pad).max(0.0),
                );
                let content = g.members.len().div_ceil(g.cols as usize) as f32 * cell.1;
                let offset = self
                    .fence_scroll
                    .get(g.group.key())
                    .copied()
                    .unwrap_or(0.0)
                    .min((content - view.h).max(0.0));
                for (k, item) in g.members.iter().enumerate() {
                    let (c, r) = (k as u32 % g.cols, k as u32 / g.cols);
                    let icon = Rect::new(
                        rect.x + fence_pad + c as f32 * cell.0,
                        rect.y + fence_head + r as f32 * cell.1 - offset,
                        cell.0,
                        cell.1,
                    );
                    // Only rows fully inside the box are drawn (and
                    // clickable): a half row would stick out of it.
                    if icon.y < view.y || icon.bottom() > view.bottom() {
                        continue;
                    }
                    icons.push(DeskIcon {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        rect: icon,
                        selected: selected(&item.id),
                        folder: item.kind == desktop_items::Kind::Folder,
                    });
                }
            }
            fences.push(Fence {
                rect,
                title: g.group.label().to_string(),
                glyph: g.group.glyph(),
                key: g.group.key(),
                count: g.members.len(),
                // The arrow follows what is drawn: a box auto-hidden and
                // rolled up shows the "expand" chevron too.
                collapsed: g.rolled,
                background: g.setting.background.clone(),
                locked: g.setting.locked,
                auto_hide: g.setting.auto_hide,
            });
        }
        (icons, fences)
    }

    /// A press on a box's title: gets ready to move it (or, on its arrow,
    /// folds it).
    pub(super) fn press_fence(&mut self, i: usize, at: (f32, f32)) -> bool {
        let size = self.config.desktop.icon_size_px();
        let scale = widgets::category_scale(size);
        let hit_scale = widgets::category_hit_scale(size);
        let fence_head = FENCE_HEAD * scale;
        let Some((key, rect)) = self.desks[i]
            .fences
            .iter()
            .find(|(_, r)| {
                r.contains(at.0, at.1)
                    && (at.1 < r.y + fence_head
                        || (at.0 > r.right() - 22.0 * hit_scale
                            && at.1 > r.bottom() - 22.0 * hit_scale))
            })
            .cloned()
        else {
            return false;
        };
        // The corner sizes it; the arrow of the title folds it.
        let resize =
            at.0 > rect.right() - 22.0 * hit_scale && at.1 > rect.bottom() - 22.0 * hit_scale;
        if !resize && at.1 < rect.y + fence_head && at.0 > rect.right() - 30.0 * hit_scale {
            self.edit_fence(&key, |f| f.collapsed = !f.collapsed);
            return true;
        }
        // Locked: the press is taken but no move starts (the title's menu
        // still opens on a right click).
        if self
            .config
            .desktop
            .fences
            .get(&key)
            .is_some_and(|f| f.locked)
        {
            return true;
        }
        // The bottom-right corner sizes it.
        let resize =
            at.0 > rect.right() - 22.0 * hit_scale && at.1 > rect.bottom() - 22.0 * hit_scale;
        self.desk_fence_drag = Some(FenceDrag {
            key,
            layer: i,
            from: at,
            start: rect,
            moved: false,
            resize,
        });
        true
    }

    /// Moves a box being dragged.
    pub(super) fn drag_fence(&mut self, i: usize, at: (f32, f32)) -> bool {
        let scale = widgets::icon_scale(self.config.desktop.icon_size_px());
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let fence_head = FENCE_HEAD * scale;
        let fence_pad = FENCE_PAD * scale;
        let Some(drag) = self.desk_fence_drag.as_mut().filter(|d| d.layer == i) else {
            return false;
        };
        let (dx, dy) = (at.0 - drag.from.0, at.1 - drag.from.1);
        if !drag.moved && dx * dx + dy * dy < 25.0 {
            return true;
        }
        drag.moved = true;
        let drag = drag.clone();
        if drag.resize {
            // Columns and rows from where the corner is dragged.
            let cols = (((at.0 - drag.start.x) - fence_pad * 2.0) / cell.0)
                .round()
                .clamp(1.0, 16.0) as u32;
            let rows = ((at.1 - drag.start.y - fence_head - fence_pad) / cell.1)
                .round()
                .max(1.0) as u32;
            let setting = self.config.desktop.fences.entry(drag.key).or_default();
            setting.columns = cols;
            setting.rows = rows;
            self.desks[i].dirty = true;
            return true;
        }
        let bounds = self.desks[i].bounds();
        let snap = |v: f32| (v / widgets::GRID).round() * widgets::GRID;
        let x = snap(drag.start.x + dx).clamp(0.0, (bounds.w - drag.start.w).max(0.0));
        let y = snap(drag.start.y + dy).clamp(0.0, (bounds.h - drag.start.h).max(0.0));
        let setting = self.config.desktop.fences.entry(drag.key).or_default();
        setting.x = x / bounds.w;
        setting.y = y / bounds.h;
        self.desks[i].dirty = true;
        true
    }

    /// Lets go of a box: it stays where it was dropped.
    pub(super) fn drop_fence(&mut self) -> bool {
        let Some(drag) = self.desk_fence_drag.take() else {
            return false;
        };
        if drag.moved {
            self.save_fences();
        }
        self.mark_desks_dirty();
        true
    }

    fn edit_fence(&mut self, key: &str, change: impl FnOnce(&mut FenceSetting)) {
        change(
            self.config
                .desktop
                .fences
                .entry(key.to_string())
                .or_default(),
        );
        self.save_fences();
        self.mark_desks_dirty();
    }

    fn save_fences(&mut self) {
        let fences = self.config.desktop.fences.clone();
        self.save_config(|c| c.desktop.fences = fences);
    }

    /// Where dragged items could land on layer `i` (free cells, as boxes)
    /// and where they will (the cells under them), or the category box
    /// under the pointer when grouped.
    pub(super) fn drop_places(&self, i: usize) -> (Vec<Rect>, Vec<Rect>, Option<String>, f32) {
        let Some(drag) = self
            .desk_icon_drag
            .as_ref()
            .filter(|d| d.moved && d.layer == i)
        else {
            return (Vec::new(), Vec::new(), None, 0.0);
        };
        let fade = drag.since.map_or(1.0, |since| {
            (since.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0)
        });
        let Some(pointer) = self.desks[i].pointer else {
            return (Vec::new(), Vec::new(), None, fade);
        };
        // Over a folder or the bin they go into it: it lights up, nothing
        // else.
        if let Some((r, _)) = self.under(i, &drag.ids, pointer) {
            return (Vec::new(), vec![r], None, fade);
        }
        if self.grouped() {
            let fence = self.desks[i]
                .fences
                .iter()
                .find(|(_, r)| r.contains(pointer.0, pointer.1))
                .map(|(key, _)| key.clone());
            return (Vec::new(), Vec::new(), fence, fade);
        }
        let work = self.icon_area(&self.desks[i]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let mut free: Vec<bool> = self
            .widget_cells(&self.desks[i], work, cols, rows)
            .iter()
            .map(|b| !b)
            .collect();
        let icons = &self.desks[i].icons;
        for (id, r) in icons {
            let (c, row) = cell_of_rect(work, cell, r);
            if !drag.ids.contains(id) && c < i64::from(cols) && row < i64::from(rows) {
                free[(c as u32 * rows + row as u32) as usize] = false;
            }
        }
        let slots = (0..cols * rows)
            .filter(|&n| free[n as usize])
            .map(|n| cell_rect(work, cell, n / rows, n % rows))
            .collect();
        let anchor = icons
            .iter()
            .find(|(id, _)| *id == drag.anchor)
            .map(|(_, r)| cell_of_rect(work, cell, r));
        let mut targets = Vec::new();
        if let Some(anchor) = anchor {
            let at = cell_at_point(work, cell, pointer, cols, rows);
            let delta = (at.0 - anchor.0, at.1 - anchor.1);
            for (id, r) in icons {
                if drag.ids.contains(id) {
                    let (c, row) = cell_of_rect(work, cell, r);
                    let c = (c + delta.0).clamp(0, i64::from(cols) - 1) as u32;
                    let row = (row + delta.1).clamp(0, i64::from(rows) - 1) as u32;
                    targets.push(cell_rect(work, cell, c, row));
                }
            }
        }
        (slots, targets, None, fade)
    }

    /// A box's menu: its columns, folding it, letting the shell place it
    /// again, and how the desktop is organized.
    pub(super) fn fence_menu(&mut self, i: usize, key: &str, at: (i32, i32)) {
        let setting = self
            .config
            .desktop
            .fences
            .get(key)
            .cloned()
            .unwrap_or_default();
        let columns: Vec<Entry> = (0..=5)
            .map(|n| {
                let label = if n == 0 {
                    word("columns_auto").to_string()
                } else {
                    n.to_string()
                };
                Entry::Check(900 + n, label, setting.columns == n)
            })
            .collect();
        let entries = vec![
            Entry::SubIcon(word("columns").into(), crate::icons::APPS, columns),
            Entry::SubIcon(
                word("background").into(),
                crate::icons::APPS,
                ["glass", "liquid", "frosted", "dark", "solid", "none"]
                    .iter()
                    .enumerate()
                    .map(|(n, name)| {
                        Entry::Check(
                            920 + n as u32,
                            word(name).to_string(),
                            setting.background == *name,
                        )
                    })
                    .collect(),
            ),
            Entry::Icon(
                910,
                word(if setting.collapsed {
                    "expand"
                } else {
                    "collapse"
                })
                .into(),
                crate::icons::EXPAND_LESS,
            ),
            Entry::Icon(
                911,
                word("place_automatically").into(),
                crate::icons::CACHED,
            ),
            Entry::Icon(
                912,
                word(if setting.locked { "unlock" } else { "lock" }).into(),
                crate::icons::LOCK,
            ),
            Entry::Icon(
                913,
                word(if setting.auto_hide {
                    "auto_hide_off"
                } else {
                    "auto_hide"
                })
                .into(),
                crate::icons::EXPAND_LESS,
            ),
            Entry::Separator,
            self.organize_entry(),
        ];
        let Some(chosen) =
            crate::menu::show_entries(self.menu_ctx(), self.desks[i].hwnd, at.0, at.1, &entries)
        else {
            return;
        };
        match chosen {
            n @ 900..=905 => self.edit_fence(key, |f| f.columns = n - 900),
            910 => self.edit_fence(key, |f| f.collapsed = !f.collapsed),
            911 => self.edit_fence(key, |f| {
                f.x = -1.0;
                f.y = -1.0;
            }),
            912 => self.edit_fence(key, |f| f.locked = !f.locked),
            913 => self.edit_fence(key, |f| f.auto_hide = !f.auto_hide),
            n @ 920..=925 => self.edit_fence(key, |f| {
                f.background = ["glass", "liquid", "frosted", "dark", "solid", "none"]
                    [(n - 920) as usize]
                    .to_string();
            }),
            n => {
                self.organize(n);
            }
        }
    }

    /// A press on an item: picks it (Ctrl adds or removes it) and gets
    /// ready to move the selection.
    pub(super) fn press_icon(&mut self, i: usize, id: String, at: (f32, f32)) {
        if ctrl_held() {
            if let Some(n) = self.desk_selected.iter().position(|s| *s == id) {
                self.desk_selected.remove(n);
            } else {
                self.desk_selected.push(id.clone());
            }
        } else if !self.desk_selected.contains(&id) {
            self.desk_selected = vec![id.clone()];
        }
        self.mark_desks_dirty();
        if self.desk_selected.contains(&id) {
            self.desk_icon_drag = Some(IconDrag {
                anchor: id,
                ids: self.desk_selected.clone(),
                layer: i,
                from: at,
                moved: false,
                since: None,
            });
        }
    }

    /// A press on bare desktop: clears the selection (unless Ctrl) and
    /// starts a selection rectangle.
    pub(super) fn press_empty(&mut self, i: usize, at: (f32, f32)) {
        if !ctrl_held() && !self.desk_selected.is_empty() {
            self.desk_selected.clear();
            self.mark_desks_dirty();
        }
        self.desk_band = Some((i, at, at, self.desk_selected.clone()));
    }

    /// The pointer moved while a rectangle is drawn: everything it touches
    /// is selected (with what was selected before, when Ctrl started it).
    pub(super) fn drag_band(&mut self, i: usize, at: (f32, f32)) -> bool {
        let Some((layer, from, _, before)) = self.desk_band.clone() else {
            return false;
        };
        if layer != i {
            return false;
        }
        self.desk_band = Some((layer, from, at, before.clone()));
        let band = band_rect(from, at);
        let mut chosen = before;
        for (id, r) in &self.desks[i].icons {
            let touches = r.x < band.right()
                && r.right() > band.x
                && r.y < band.bottom()
                && r.bottom() > band.y;
            if touches && !chosen.contains(id) {
                chosen.push(id.clone());
            }
        }
        self.desk_selected = chosen;
        self.desks[i].dirty = true;
        true
    }

    /// The selection rectangle being drawn, if any, on layer `i`.
    pub(super) fn band_on(&self, i: usize) -> Option<Rect> {
        self.desk_band
            .as_ref()
            .filter(|(layer, from, to, _)| {
                *layer == i && (from.0 - to.0).abs() + (from.1 - to.1).abs() > 4.0
            })
            .map(|(_, from, to, _)| band_rect(*from, *to))
    }

    /// A click on an item (no drag): a second one soon after opens it; a
    /// plain click keeps only it selected.
    pub(super) fn click_icon(&mut self, id: &str) {
        if !ctrl_held() {
            self.desk_selected = vec![id.to_string()];
            self.mark_desks_dirty();
        }
        let now = Instant::now();
        // SAFETY: Reads a system setting.
        let window = std::time::Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
        let double = self
            .desk_click
            .as_ref()
            .is_some_and(|(at, last)| last == id && now.duration_since(*at) <= window);
        if double {
            self.desk_click = None;
            super::desk::open_item(id.to_string());
        } else {
            self.desk_click = Some((now, id.to_string()));
        }
    }

    /// The folder at `at` on layer `i` that the dragged items `ids` can go
    /// into: where it is drawn and its path. Never one of them.
    fn under(&self, i: usize, ids: &[String], at: (f32, f32)) -> Option<(Rect, DropInto)> {
        let (id, r) = self.desks[i]
            .icons
            .iter()
            .find(|(id, r)| r.contains(at.0, at.1) && !ids.contains(id))?;
        let item = self.desk_items.iter().find(|item| item.id == *id)?;
        if self.files_of(ids).is_empty() {
            return None;
        }
        if item.id == desktop_items::RECYCLE_BIN {
            return Some((*r, DropInto::Bin));
        }
        if item.kind != desktop_items::Kind::Folder {
            return None;
        }
        // A shortcut to a folder leads to it.
        let folder = if item.target.is_empty() {
            item.path.clone()?
        } else {
            PathBuf::from(&item.target)
        };
        Some((*r, DropInto::Folder(folder)))
    }

    /// The files and folders among these items (the Recycle Bin is none).
    fn files_of(&self, ids: &[String]) -> Vec<PathBuf> {
        self.desk_items
            .iter()
            .filter(|item| ids.contains(&item.id))
            .filter_map(|item| item.path.clone())
            .collect()
    }

    /// Moves the dragged items into a folder or the bin, off the UI thread:
    /// Windows may ask something, or take its time.
    fn put_into(&mut self, ids: &[String], place: DropInto) {
        let files = self.files_of(ids);
        self.desk_selected.clear();
        self.mark_desks_dirty();
        let _ = std::thread::Builder::new()
            .name("move-files".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                match place {
                    DropInto::Folder(folder) => desktop_items::move_into(&files, &folder),
                    DropInto::Bin => desktop_items::recycle(&files),
                };
            });
    }

    /// Opens the launcher's field with the item's name in it, to change it.
    fn ask_icon_name(&mut self, id: &str) {
        let item = self.desk_items.iter().find(|item| item.id == id);
        // The Recycle Bin is no file, and without the launcher there is
        // nowhere to type.
        let Some(name) = item
            .filter(|item| item.path.is_some() && self.config.launcher.enabled)
            .map(|item| item.name.clone())
        else {
            return desktop_items::properties(id);
        };
        self.open_launcher_at(&format!("rename {name}"));
        self.launcher.renaming = Some((id.to_string(), name));
        self.refresh_launcher();
    }

    /// Renames the item asked for; `false` if the name is taken. Its place
    /// and its category go with it.
    pub(super) fn rename_icon(&mut self, typed: &str) -> bool {
        let Some((id, shown)) = self.launcher.renaming.clone() else {
            return true;
        };
        let to = desktop_items::renamed(Path::new(&id), &shown, typed);
        let new = to.to_string_lossy().to_string();
        if new == id {
            return true;
        }
        let (old_key, new_key) = (id.to_lowercase(), new.to_lowercase());
        if old_key != new_key && to.exists() {
            self.tell(
                crate::modules::notice::Kind::Failed,
                word("rename_taken"),
                typed,
            );
            return false;
        }
        let desktop = &mut self.config.desktop;
        if let Some(cell) = desktop.icon_cells.get(&old_key).copied() {
            desktop.icon_cells.insert(new_key.clone(), cell);
            self.save_icon_cells();
        }
        if let Some(category) = self.config.desktop.icon_categories.get(&old_key).cloned() {
            self.save_config(|c| {
                c.desktop.icon_categories.insert(new_key, category);
            });
        }
        self.desk_selected.clear();
        let _ = std::thread::Builder::new()
            .name("rename-file".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                desktop_items::rename(Path::new(&id), &to);
            });
        true
    }

    /// Drops the dragged items: in a folder or the bin, they go into it; in a category box, they take its category;
    /// placed freely, they keep their arrangement around the item grabbed.
    pub(super) fn drop_icons(&mut self, i: usize, drag: &IconDrag, at: (f32, f32)) {
        if let Some((_, place)) = self.under(i, &drag.ids, at) {
            return self.put_into(&drag.ids, place);
        }
        if self.grouped() {
            let fence = self.desks[i]
                .fences
                .iter()
                .find(|(_, r)| r.contains(at.0, at.1))
                .map(|(key, _)| key.clone());
            if let Some(key) = fence {
                self.set_category(&drag.ids, Some(&key));
            }
            return;
        }
        let work = self.icon_area(&self.desks[i]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let current: Vec<(String, Rect)> = self.desks[i].icons.clone();
        let Some(anchor) = current
            .iter()
            .find(|(id, _)| *id == drag.anchor)
            .map(|(_, r)| cell_of_rect(work, cell, r))
        else {
            return;
        };
        let target = cell_at_point(work, cell, at, cols, rows);
        let delta = (target.0 - anchor.0, target.1 - anchor.1);
        // What stays put holds its cell; widgets hold theirs.
        let mut free: Vec<bool> = self
            .widget_cells(&self.desks[i], work, cols, rows)
            .iter()
            .map(|b| !b)
            .collect();
        let index = |c: i64, r: i64| (c as u32 * rows + r as u32) as usize;
        for (id, r) in &current {
            if !drag.ids.contains(id) {
                let (c, r) = cell_of_rect(work, cell, r);
                if c < i64::from(cols) && r < i64::from(rows) {
                    free[index(c, r)] = false;
                }
            }
        }
        let mut moving: Vec<(String, (i64, i64))> = current
            .iter()
            .filter(|(id, _)| drag.ids.contains(id))
            .map(|(id, r)| (id.clone(), cell_of_rect(work, cell, r)))
            .collect();
        moving.sort_by_key(|(_, (c, r))| (*c, *r));
        for (id, r) in &current {
            let (c, row) = cell_of_rect(work, cell, r);
            self.config
                .desktop
                .icon_cells
                .insert(id.to_lowercase(), [c as u32, row as u32]);
        }
        for (id, (c, r)) in moving {
            let want = (
                (c + delta.0).clamp(0, i64::from(cols) - 1),
                (r + delta.1).clamp(0, i64::from(rows) - 1),
            );
            let spot = if free[index(want.0, want.1)] {
                Some((want.0 as u32, want.1 as u32))
            } else {
                widgets::nearest_free((want.0 as u32, want.1 as u32), rows, &free)
            };
            if let Some((c, r)) = spot {
                free[(c * rows + r) as usize] = false;
                self.config
                    .desktop
                    .icon_cells
                    .insert(id.to_lowercase(), [c, r]);
            }
        }
        self.save_icon_cells();
        self.mark_desks_dirty();
    }

    /// Gives items a category (`None`: back to the guessed one).
    fn set_category(&mut self, ids: &[String], key: Option<&str>) {
        for id in ids {
            let lower = id.to_lowercase();
            let guessed = self
                .desk_items
                .iter()
                .find(|item| item.id == *id)
                .map(|item| desk_group(item, &std::collections::BTreeMap::new()).key());
            match key {
                Some(key) if Some(key) != guessed => {
                    self.config
                        .desktop
                        .icon_categories
                        .insert(lower, key.to_string());
                }
                _ => {
                    self.config.desktop.icon_categories.remove(&lower);
                }
            }
        }
        let chosen = self.config.desktop.icon_categories.clone();
        self.save_config(|c| c.desktop.icon_categories = chosen);
        self.mark_desks_dirty();
    }

    /// Lays every item out again, column by column: by name, or by type
    /// (category, then name).
    fn sort_icons(&mut self, by_type: bool) {
        let mut order: Vec<usize> = (0..self.desk_items.len()).collect();
        if by_type {
            let chosen = self.config.desktop.icon_categories.clone();
            order.sort_by_key(|&n| {
                let item = &self.desk_items[n];
                let group = desk_group(item, &chosen);
                (
                    DESK_GROUPS
                        .iter()
                        .position(|g| *g == group)
                        .unwrap_or(usize::MAX),
                    item.name.to_lowercase(),
                )
            });
        }
        let Some(main) = (0..self.desks.len()).find(|&i| self.desk_number(i) == 0) else {
            return;
        };
        let work = self.icon_area(&self.desks[main]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let blocked = self.widget_cells(&self.desks[main], work, cols, rows);
        let cells = widgets::place_icons(cols, rows, &blocked, &vec![None; order.len()]);
        self.config.desktop.icon_cells.clear();
        for (slot, &n) in order.iter().enumerate() {
            if let Some((c, r)) = cells[slot] {
                self.config
                    .desktop
                    .icon_cells
                    .insert(self.desk_items[n].id.to_lowercase(), [c, r]);
            }
        }
        self.set_arrange("free");
        self.save_icon_cells();
    }

    fn set_arrange(&mut self, arrange: &str) {
        let arrange = arrange.to_string();
        self.config.desktop.arrange.clone_from(&arrange);
        self.save_config(|c| c.desktop.arrange = arrange);
        self.mark_desks_dirty();
    }

    /// The "Organize" submenu of the desktop's menu (ids 700…).
    pub(super) fn organize_entry(&self) -> Entry {
        Entry::SubIcon(
            word("organize").into(),
            crate::icons::SORT_BY_ALPHA,
            vec![
                Entry::Check(700, word("arrange_free").into(), !self.grouped()),
                Entry::Check(701, word("arrange_categories").into(), self.grouped()),
                Entry::Separator,
                Entry::Icon(702, word("sort_name").into(), crate::icons::SORT_BY_ALPHA),
                Entry::Icon(703, word("sort_type").into(), crate::icons::APPS),
            ],
        )
    }

    /// Runs a choice of the "Organize" submenu; `false` if it was not one.
    pub(super) fn organize(&mut self, chosen: u32) -> bool {
        match chosen {
            700 => self.set_arrange("free"),
            701 => self.set_arrange("categories"),
            702 => self.sort_icons(false),
            703 => self.sort_icons(true),
            _ => return false,
        }
        true
    }

    /// The menu of the selected items: Windows' own (Open with, Send to,
    /// Copy, Delete…), with "Move to category" when they are grouped.
    pub(super) fn icon_menu(&mut self, i: usize, at: (i32, i32)) {
        let ids = self.desk_selected.clone();
        if ids.is_empty() {
            return;
        }
        let mut ours = Vec::new();
        if self.grouped() {
            let mut groups: Vec<Entry> = DESK_GROUPS
                .iter()
                .enumerate()
                .map(|(n, g)| Entry::Icon(800 + n as u32, g.label().into(), g.glyph()))
                .collect();
            groups.push(Entry::Separator);
            groups.push(Entry::Icon(
                899,
                word("guess_category").into(),
                crate::icons::CACHED,
            ));
            ours.push(Entry::SubIcon(
                word("move_to_category").into(),
                crate::icons::FOLDER,
                groups,
            ));
        }
        // A program or shortcut (a game's launcher) can join the bar.
        const PIN: u32 = 700;
        let pinnable = ids.len() == 1 && {
            let lower = ids[0].to_lowercase();
            [".exe", ".lnk", ".url", ".bat", ".cmd"]
                .iter()
                .any(|ext| lower.ends_with(ext))
        };
        if pinnable {
            ours.push(Entry::Icon(
                PIN,
                crate::strings::text().pin_to_bar.into(),
                crate::icons::ADD,
            ));
        }
        let target = if ids.len() == 1 {
            crate::menu::ShellTarget::Item(&ids[0])
        } else {
            crate::menu::ShellTarget::Items(&ids)
        };
        let choice = crate::menu::show_shell(
            self.menu_ctx(),
            self.desks[i].hwnd,
            at.0,
            at.1,
            &target,
            &ours,
            true,
        );
        match choice {
            crate::menu::ShellChoice::Rename => self.ask_icon_name(&ids[0]),
            crate::menu::ShellChoice::Ours(899) => self.set_category(&ids, None),
            crate::menu::ShellChoice::Ours(PIN) => self.pin_path(&ids[0]),
            crate::menu::ShellChoice::Ours(n)
                if (800..800 + DESK_GROUPS.len() as u32).contains(&n) =>
            {
                let key = DESK_GROUPS[(n - 800) as usize].key();
                self.set_category(&ids, Some(key));
            }
            _ => {}
        }
        // A copy, delete or rename shows in the folder within a moment.
        self.request_desk_items();
    }
}

fn cell_rect(work: Rect, cell: (f32, f32), c: u32, r: u32) -> Rect {
    Rect::new(
        work.x + c as f32 * cell.0,
        work.y + r as f32 * cell.1,
        cell.0,
        cell.1,
    )
}

fn cell_of_rect(work: Rect, cell: (f32, f32), rect: &Rect) -> (i64, i64) {
    (
        ((rect.x - work.x) / cell.0).round().max(0.0) as i64,
        ((rect.y - work.y) / cell.1).round().max(0.0) as i64,
    )
}

fn cell_at_point(
    work: Rect,
    cell: (f32, f32),
    point: (f32, f32),
    cols: u32,
    rows: u32,
) -> (i64, i64) {
    (
        (((point.0 - work.x) / cell.0).floor() as i64).clamp(0, i64::from(cols) - 1),
        (((point.1 - work.y) / cell.1).floor() as i64).clamp(0, i64::from(rows) - 1),
    )
}

fn band_rect(a: (f32, f32), b: (f32, f32)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_target_uses_the_selected_icon_cell_size() {
        let work = Rect::new(100.0, 50.0, 1200.0, 800.0);
        for size in [16, 32, 46, 64] {
            let cell = widgets::icon_cell(size);
            let point = (work.x + cell.0 * 1.5, work.y + cell.1 * 2.5);

            assert_eq!(cell_at_point(work, cell, point, 4, 4), (1, 2));
        }
    }

    #[test]
    fn drag_target_clamps_to_the_grid_edges() {
        let work = Rect::new(100.0, 50.0, 500.0, 400.0);
        let cell = widgets::icon_cell(32);

        assert_eq!(cell_at_point(work, cell, (0.0, 0.0), 4, 4), (0, 0));
        assert_eq!(cell_at_point(work, cell, (900.0, 900.0), 4, 4), (3, 3));
    }
}
