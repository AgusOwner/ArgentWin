//! The gallery of an app group from the bar (Games, Office…): its apps as
//! large icons on soft tiles with their names, opened beside the group's
//! tile. The apps the bar has no room for come out as a second, thin bar.

use norbanner_core::geom::Rect;

use super::bar::app_cell;
use crate::{
    actions::Action,
    icons,
    render::paint::TextStyle,
    state::{DesktopApp, image_key},
    strings::word,
    ui::{Ctx, Ui},
};

/// Beyond this many rows the gallery grows wider instead of taller.
const MAX_ROWS: usize = 5;

/// How many apps a row holds: close to a square, so a few apps show large
/// side by side and many do not make a long strip.
fn columns(apps: usize) -> usize {
    match apps {
        0..=2 | 4 => 2,
        3 | 5..=9 => 3,
        _ => apps.div_ceil(MAX_ROWS).max(4),
    }
}

/// An app's place in the grid: its tile and the name under it.
fn cell(ctx: &Ctx) -> (f32, f32) {
    let tile = tile_side(ctx);
    (
        (tile * 1.65).round(),
        (tile + label_height(ctx) + ctx.t.spacing.small).round(),
    )
}

fn tile_side(ctx: &Ctx) -> f32 {
    (ctx.t.bar_inner * 1.5).round()
}

fn label_height(ctx: &Ctx) -> f32 {
    ctx.t.font.smaller * 1.9
}

fn header_height(ctx: &Ctx) -> f32 {
    ctx.t.font.normal * 2.6
}

/// The gallery's size for a group holding `apps` apps.
pub fn size(ctx: &Ctx, apps: usize) -> (f32, f32) {
    let t = ctx.t;
    let (cw, ch) = cell(ctx);
    let columns = columns(apps);
    let rows = apps.div_ceil(columns).max(1);
    (
        columns as f32 * cw + t.padding.medium * 2.0,
        header_height(ctx) + rows as f32 * ch + t.padding.medium * 2.0,
    )
}

/// The name of the app `id`: the Start menu's, else the file's.
fn app_name(ui: &Ui, id: &str) -> String {
    let name = ui
        .state
        .apps
        .iter()
        .find(|a| a.id.eq_ignore_ascii_case(id))
        .map(|a| a.name.clone())
        .or_else(|| ui.state.icons.name(id))
        .unwrap_or_else(|| id.rsplit(['\\', '/']).next().unwrap_or(id).to_string());
    plain_name(&name).to_string()
}

/// "WoW.exe - Shortcut" (what Windows names a new shortcut) reads "WoW".
fn plain_name(name: &str) -> &str {
    const SHORTCUT: [&str; 4] = [
        " - Shortcut",
        " - Acceso directo",
        " - Raccourci",
        " - Atalho",
    ];
    let name = SHORTCUT
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name);
    match name.rsplit_once('.') {
        Some((stem, end))
            if !stem.is_empty()
                && (end.eq_ignore_ascii_case("exe") || end.eq_ignore_ascii_case("lnk")) =>
        {
            stem
        }
        _ => name,
    }
}

pub fn draw(ui: &mut Ui, rect: Rect, folder: Option<&norbanner_config::BarFolder>) {
    let Some(folder) = folder else { return };
    let t = *ui.t;
    let pal = *ui.pal;
    let ctx = ui.ctx();
    let header_h = header_height(&ctx);
    let (cw, ch) = cell(&ctx);
    let side = tile_side(&ctx);
    let label_h = label_height(&ctx);
    let radius = side * 0.28;
    let area = rect.inset(t.padding.medium);

    // The group's name, centred over its apps.
    ui.p.text(
        &folder.name,
        Rect::new(area.x, area.y, area.w, header_h),
        TextStyle::new(t.font.normal).weight(700.0).center(),
        pal.on_surface,
    );

    let top = area.y + header_h;
    if folder.apps.is_empty() {
        // Nothing yet: how to fill it.
        ui.p.text(
            word("folder_empty"),
            Rect::new(area.x, top, area.w, ch).inset(t.padding.small),
            TextStyle::new(t.font.small).center().wrap(),
            pal.on_surface_variant,
        );
        return;
    }
    let per_row = columns(folder.apps.len());
    let label = TextStyle::new(t.font.smaller).center();
    for (k, id) in folder.apps.iter().enumerate() {
        let (col, row) = ((k % per_row) as f32, (k / per_row) as f32);
        let place = Rect::new(area.x + col * cw, top + row * ch, cw, ch);
        let tile = Rect::new(place.x + (cw - side) / 2.0, place.y, side, side);
        let over = ui.hovered(place);
        if over {
            ui.p.glow(tile, radius, pal.primary.with_alpha(0.3), 8.0);
        }
        ui.p.rect(
            tile,
            radius,
            pal.on_surface.with_alpha(if over { 0.15 } else { 0.07 }),
        );
        // The name is part of the app: it opens it too.
        ui.click(place, Action::Launch(id.clone()));
        let (cx, cy) = tile.center();
        let icon_side = side * if over { 0.72 } else { 0.66 };
        if let Some(image) = ui.state.icons.get(id) {
            let icon = Rect::new(
                cx - icon_side / 2.0,
                cy - icon_side / 2.0,
                icon_side,
                icon_side,
            );
            ui.p.image_fit(image_key(id), &image, icon);
        } else {
            ui.p.icon(icons::APPS, cx, cy, icon_side * 0.8, 0.0, pal.outline);
        }
        let name = app_name(ui, id);
        ui.p.text(
            &name,
            Rect::new(place.x + 2.0, tile.bottom() + 2.0, place.w - 4.0, label_h),
            label,
            if over {
                pal.on_surface
            } else {
                pal.on_surface_variant
            },
        );
    }
}

/// The second bar's size for `apps` apps: a single line along the bar,
/// beside it. Its tiles are the bar's, smaller only when so many would not
/// fit in `room`. `upright`: the bar is on the left or the right.
pub fn strip_size(ctx: &Ctx, apps: usize, room: f32, upright: bool) -> (f32, f32) {
    let pad = ctx.t.padding.small * 2.0;
    let (side, gap) = (app_cell(ctx.t), ctx.t.spacing.extra_small);
    let apps = apps.max(1) as f32;
    let line = apps * (side + gap) - gap;
    let fit = ((room - pad) / line).clamp(0.1, 1.0);
    let (long, thick) = (line * fit + pad, side * fit + pad);
    if upright {
        (thick, long)
    } else {
        (long, thick)
    }
}

/// The apps the bar has no room for, each with its desktop: a second bar of
/// the same tiles beside the first, one after another the way that one goes.
pub fn draw_more(ui: &mut Ui, rect: Rect, apps: &[(usize, DesktopApp)], upright: bool) {
    let pal = *ui.pal;
    let area = rect.inset(ui.t.padding.small);
    // Upright, the first is at the top and the rest go down.
    let (long, side) = if upright {
        (area.h, area.w)
    } else {
        (area.w, area.h)
    };
    let step = (long - side) / (apps.len().max(2) - 1) as f32;
    let front = ui.state.active.as_ref().map(|w| w.hwnd);
    let current = ui.state.desktops.current;
    for (k, (desktop, app)) in apps.iter().enumerate() {
        let along = k as f32 * step;
        let (dx, dy) = if upright { (0.0, along) } else { (along, 0.0) };
        let tile = Rect::new(area.x + dx, area.y + dy, side, side);
        let radius = side * 0.24;
        let open = !app.windows.is_empty();
        if front.is_some_and(|hwnd| app.windows.contains(&hwnd)) {
            ui.p.rect(tile, radius, pal.primary.with_alpha(0.22));
            ui.p.outline(tile, radius, 1.5, pal.primary.with_alpha(0.8));
        } else if open {
            ui.p.rect(tile, radius, pal.on_surface.with_alpha(0.07));
        }
        let over = ui.button(tile, radius, pal.on_surface, app.action(*desktop));
        // As in the bar: pins that are not open, and other desktops.
        let opacity = match (open, *desktop == current) {
            _ if over => 1.0,
            (true, true) => 1.0,
            (false, _) => 0.65,
            (true, false) => 0.5,
        };
        if let Some(image) = ui.state.icons.get(&app.app_id) {
            let icon = tile.inset(side * if over { 0.06 } else { 0.1 });
            ui.p.faded(opacity, |p| {
                p.image_fit(image_key(&app.app_id), &image, icon);
            });
        } else {
            let (x, y) = tile.center();
            ui.p.circle(x, y, side / 6.0, pal.outline);
        }
        if app.windows.len() > 1 {
            super::bar::windows_badge(ui, tile, app.windows.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_bar_is_always_a_single_line_that_fits() {
        let config = norbanner_config::Config::default();
        let tokens = crate::tokens::Tokens::for_scale(&config, 1.0);
        let state = crate::state::SystemState::default();
        let ctx = Ctx {
            t: &tokens,
            config: &config,
            state: &state,
        };
        let one = strip_size(&ctx, 1, 900.0, true);
        for apps in 1..80 {
            let (w, h) = strip_size(&ctx, apps, 900.0, true);
            // Never wider than one app, nor past the room.
            assert!(w <= one.0 && h <= 900.01, "{apps}: {w}x{h}");
            assert_eq!(strip_size(&ctx, apps, 900.0, false), (h, w));
        }
        // Down, at full size, while there is room.
        let (w, h) = strip_size(&ctx, 5, 900.0, true);
        assert!(w == one.0 && h > w * 3.0, "{w}x{h}");
    }

    #[test]
    fn the_grid_stays_compact() {
        assert_eq!(columns(0), 2);
        assert_eq!(columns(4), 2);
        assert_eq!(columns(9), 3);
        assert_eq!(columns(20), 4);
        for apps in 1..80_usize {
            assert!(apps.div_ceil(columns(apps)) <= MAX_ROWS, "{apps}");
        }
    }

    #[test]
    fn names_lose_what_windows_adds_only() {
        assert_eq!(plain_name("WoW.exe"), "WoW");
        assert_eq!(plain_name("WoW.exe - Acceso directo"), "WoW");
        assert_eq!(plain_name("Node.js"), "Node.js");
        assert_eq!(plain_name(".exe"), ".exe");
    }
}
