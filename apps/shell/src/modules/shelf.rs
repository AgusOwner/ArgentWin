//! The shelf along the dashboard's foot: files let go on it wait there, and
//! are dragged from it to a folder or another app (see `crate::shelf`). What
//! was copied can be pasted there too.

use crate::{
    actions::Action, icons, render::paint::TextStyle, state::image_key, strings::word, ui::Ui,
};
use norbanner_core::geom::Rect;

pub fn draw(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let state = ui.state;
    let shelf = &state.shelf;
    let radius = t.rounding.extra_large.min(rect.h / 2.0);
    ui.card(rect, radius);
    if shelf.receiving {
        ui.p.rect(rect, radius, pal.primary.with_alpha(0.16));
        ui.p.outline(rect.inset(1.0), radius, 1.5, pal.primary.with_alpha(0.8));
    }
    let area = Rect::new(
        rect.x + t.padding.large,
        rect.y + t.padding.small,
        rect.w - t.padding.large * 2.0,
        rect.h - t.padding.small * 2.0,
    );

    if shelf.items.is_empty() || shelf.receiving {
        // What it is for, or that it is ready to take the files.
        let (key, colour) = if shelf.receiving {
            ("shelf_drop", pal.primary)
        } else {
            ("shelf_empty", pal.on_surface_variant)
        };
        if !shelf.receiving {
            ui.button(rect, radius, pal.on_surface, Action::ShelfPaste);
        }
        let style = TextStyle::new(t.font.small).weight(500.0);
        let icon = t.icon.medium;
        let gap = t.spacing.small;
        let wide =
            ui.p.measure(word(key), style)
                .0
                .min(area.w - icon - gap - 2.0);
        let left = area.x + (area.w - wide - icon - gap) / 2.0;
        ui.p.icon(
            icons::CONTENT_PASTE,
            left + icon / 2.0,
            area.y + area.h / 2.0,
            icon,
            0.0,
            colour,
        );
        ui.p.text(
            word(key),
            Rect::new(left + icon + gap, area.y, wide + 2.0, area.h),
            style,
            colour,
        );
        return;
    }

    // Takes everything off, at the end.
    let d = t.font.normal * 2.2;
    let bin = Rect::new(area.right() - d, area.y + (area.h - d) / 2.0, d, d);
    ui.icon_button(
        bin,
        icons::CLOSE,
        t.icon.small,
        0.0,
        None,
        pal.on_surface_variant,
        Action::ShelfClear,
    );
    let paste = Rect::new(bin.x - d, bin.y, d, d);
    ui.icon_button(
        paste,
        icons::CONTENT_PASTE,
        t.icon.small,
        0.0,
        None,
        pal.on_surface_variant,
        Action::ShelfPaste,
    );
    let gap = t.spacing.small;
    let room = paste.x - gap - area.x;
    let width = area.h * 1.3;
    let fit = (((room + gap) / (width + gap)).floor() as usize).max(1);
    let first = shelf.first.min(shelf.items.len().saturating_sub(fit));
    if shelf.items.len() > fit {
        ui.scroll(rect, Action::ShelfScroll(0));
    }
    let label_h = t.font.small * 1.35;
    for (n, path) in shelf.items.iter().skip(first).take(fit).enumerate() {
        let tile = Rect::new(area.x + n as f32 * (width + gap), area.y, width, area.h);
        let id = path.display().to_string();
        let over = ui.button(
            tile,
            t.rounding.small,
            pal.on_surface,
            Action::OpenPath(path.clone()),
        );
        let picture = Rect::new(tile.x, tile.y, tile.w, tile.h - label_h).inset(1.5);
        if let Some(image) = shelf.thumbs.get(path) {
            ui.p.image_fit(image_key(&format!("shelf:{id}")), image, picture);
        } else if let Some(image) = state.icons.get(&id) {
            ui.p.image_fit(image_key(&id), &image, picture);
        } else {
            let (cx, cy) = picture.center();
            ui.p.icon(icons::FOLDER, cx, cy, t.icon.medium, 0.0, pal.outline);
        }
        let name = path
            .file_name()
            .map_or_else(|| id.clone(), |n| n.to_string_lossy().into_owned());
        ui.p.text(
            &name,
            Rect::new(tile.x + 2.0, tile.bottom() - label_h, tile.w - 4.0, label_h),
            TextStyle::new(t.font.small * 0.85).center(),
            pal.on_surface,
        );
        if over {
            // Off the shelf; the file stays where it is.
            let d = t.font.normal * 1.25;
            ui.icon_button(
                Rect::new(tile.right() - d, tile.y, d, d),
                icons::CLOSE,
                d * 0.75,
                0.0,
                Some(pal.surface_container_highest.with_alpha(0.95)),
                pal.on_surface,
                Action::ShelfRemove(path.clone()),
            );
        }
    }
}
