//! The desktop editor's inspector: everything about the chosen widget, on a
//! small glass panel beside it. It takes the height the screen leaves it and
//! scrolls past that; long choices (styles, fonts) open as lists over it.

use std::f32::consts::TAU;

use norbanner_config::{WIDGET_PARTS, WIDGET_STYLES, Widget};
use norbanner_core::geom::Rect;
use norbanner_shell::icons::IconImage;
use norbanner_theme::Color;

use crate::{
    actions::{Action, Desk, DeskList},
    icons,
    modules::widgets::{DeskView, liquid_glass},
    render::paint::TextStyle,
    state,
    strings::{text, word},
    ui::{Hit, HitKind, Ui},
};

const WIDTH: f32 = 304.0;
const PAD: f32 = 14.0;
const INNER: f32 = WIDTH - PAD * 2.0;
/// The column of names, left of each control.
const NAMES: f32 = 84.0;
/// A row's control, and from one row to the next.
const ROW: f32 = 28.0;
const STEP: f32 = ROW + 7.0;
/// The colour wheel, across.
const WHEEL: f32 = 124.0;
/// A row of an open list.
const ITEM: f32 = 28.0;
/// The darkest the slider goes: in full black the hue would be lost.
const DARKEST: f32 = 0.08;

/// Cards a widget can have behind it.
const BACKGROUNDS: [&str; 4] = ["glass", "liquid", "solid", "none"];

/// One choice of a list: its name, whether it is the chosen one, what
/// choosing it does, and the font it is written in.
type Choice = (String, bool, Action, String);

/// Turns a widget (its number) this many degrees, one way or the other.
type Turn = fn(usize, i32) -> Desk;

/// The styles a kind of widget offers.
fn styles(kind: &str) -> &'static [&'static str] {
    WIDGET_STYLES
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(&[], |(_, s)| s)
}

fn choices(list: DeskList, index: usize, widget: &Widget) -> Vec<Choice> {
    match list {
        DeskList::Style => styles(&widget.kind)
            .iter()
            .map(|s| {
                (
                    word(s).to_string(),
                    widget.style == *s,
                    Action::Desk(Desk::SetStyle(index, (*s).to_string())),
                    String::new(),
                )
            })
            .collect(),
        DeskList::Background => BACKGROUNDS
            .iter()
            .map(|b| {
                (
                    word(b).to_string(),
                    widget.background == *b,
                    Action::Desk(Desk::SetBackground(index, (*b).to_string())),
                    String::new(),
                )
            })
            .collect(),
        // Each font named in itself.
        DeskList::Font => std::iter::once((
            word("font_theme").to_string(),
            widget.font.is_empty(),
            Action::Desk(Desk::SetFont(index, String::new())),
            String::new(),
        ))
        .chain(crate::render::paint::faces().into_iter().map(|f| {
            (
                f.clone(),
                widget.font == f,
                Action::Desk(Desk::SetFont(index, f.clone())),
                f,
            )
        }))
        .collect(),
    }
}

/// Draws the panel for `widget` (number `index`), which sits `at`, within
/// `area`: what the bar, the frame and the toolbar leave free.
pub fn draw(
    ui: &mut Ui,
    bounds: Rect,
    area: Rect,
    index: usize,
    widget: &Widget,
    at: Rect,
    view: DeskView,
) {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    // On the side away from the widget.
    let x = if at.center().0 > area.center().0 {
        area.x + 16.0
    } else {
        area.right() - WIDTH - 16.0
    };
    let head = PAD + 28.0 + 8.0;
    let note = widget
        .in_depth()
        .then(|| crate::modules::clocks::depth_note(ui, at, bounds))
        .flatten();
    // Once off screen, to know its height; nothing of it can be pressed.
    let before = ui.hits.len();
    let content = rows(ui, x + PAD, -10_000.0, index, widget, view, note).0 + 10_000.0;
    ui.hits.truncate(before);

    let height = (head + content + PAD).min(area.h);
    let panel = Rect::new(x, area.y, WIDTH, height);
    ui.p.glow(
        panel,
        22.0 * rounding,
        Color::rgba(0.0, 0.0, 0.0, 0.4),
        16.0,
    );
    liquid_glass(ui, panel, 22.0 * rounding, bounds);
    ui.p.rect(panel, 22.0 * rounding, p.surface_container.fade(0.86));
    // A press on the panel keeps the widget chosen.
    ui.click(panel, Action::Desk(Desk::Select(Some(index))));
    title(ui, panel, widget);

    // What does not fit scrolls under the title.
    let window = Rect::new(x, panel.y + head, WIDTH, (height - head - PAD).max(0.0));
    let hidden = (content - window.h).max(0.0);
    let scroll = view.panel_scroll.clamp(0.0, hidden);
    if hidden > 0.5 {
        ui.scroll(panel, Action::Desk(Desk::ScrollPanel(hidden.ceil() as i32)));
    }
    let first = ui.hits.len();
    ui.p.clip(window);
    let (_, open) = rows(ui, x + PAD, window.y - scroll, index, widget, view, note);
    ui.p.unclip();
    let cut = ui.hits.split_off(first);
    ui.hits
        .extend(cut.into_iter().filter_map(|hit| within(hit, window)));
    thumb(ui, window, scroll, hidden);

    if let (Some(list), Some(select)) = (view.list, open) {
        popup(ui, bounds, area, index, widget, list, select, view);
    }
}

/// `hit` where `window` shows it. A colour control keeps its whole
/// rectangle, which is what its value is measured against, while it shows.
fn within(hit: Hit, window: Rect) -> Option<Hit> {
    let r = hit.rect;
    let top = r.y.max(window.y);
    let bottom = r.bottom().min(window.bottom());
    if bottom <= top {
        return None;
    }
    let rect = match hit.kind {
        HitKind::ColorWheel(..) | HitKind::ColorShade(..) => r,
        _ => Rect::new(r.x, top, r.w, bottom - top),
    };
    Some(Hit { rect, ..hit })
}

/// The bar that tells how far something is scrolled.
fn thumb(ui: &mut Ui, window: Rect, scroll: f32, hidden: f32) {
    if hidden <= 0.5 {
        return;
    }
    let h = (window.h * window.h / (window.h + hidden)).max(20.0);
    let y = window.y + (window.h - h) * scroll / hidden;
    ui.p.rect(
        Rect::new(window.right() - 6.0, y, 3.0, h),
        1.5,
        ui.pal.on_surface.with_alpha(0.35),
    );
}

fn title(ui: &mut Ui, panel: Rect, widget: &Widget) {
    let p = *ui.pal;
    let (name, glyph) = kind_title(&widget.kind);
    let y = panel.y + PAD;
    ui.p.icon(glyph, panel.x + PAD + 10.0, y + 14.0, 20.0, 1.0, p.primary);
    ui.p.text(
        &name,
        Rect::new(panel.x + PAD + 28.0, y, INNER - 60.0, 28.0),
        TextStyle::new(15.5).weight(700.0),
        p.on_surface,
    );
    ui.icon_button(
        Rect::new(panel.right() - PAD - 26.0, y + 1.0, 26.0, 26.0),
        icons::CLOSE,
        17.0,
        0.0,
        None,
        p.on_surface_variant,
        Action::Desk(Desk::Select(None)),
    );
}

/// The kind's name and icon.
fn kind_title(kind: &str) -> (String, char) {
    let s = text();
    match kind {
        "clock" => (s.w_clock.into(), icons::SCHEDULE),
        "music" => (s.w_music.into(), icons::MUSIC_NOTE),
        "lyrics" => (word("lyrics").into(), icons::CHAT),
        "calendar" => (s.w_calendar.into(), icons::APPS),
        "notes" => (s.w_notes.into(), icons::CONTENT_PASTE),
        "system" => (s.w_system.into(), icons::MEMORY),
        "claude" => ("Claude".into(), icons::TERMINAL),
        "visualizer" => (word("visualizer").into(), icons::GRAPHIC_EQ),
        _ => (kind.into(), icons::APPS),
    }
}

/// Every setting from (`x`, `y`) down. Returns the y below them, and where
/// the control of the open list is.
fn rows(
    ui: &mut Ui,
    x: f32,
    mut y: f32,
    index: usize,
    widget: &Widget,
    view: DeskView,
    note: Option<&str>,
) -> (f32, Option<Rect>) {
    let mut open = None;
    let mut select_row = |ui: &mut Ui, y: f32, label: &str, list: DeskList| {
        let r = select(ui, x, y, label, list, index, widget, view);
        if view.list == Some(list) {
            open = Some(r);
        }
    };
    if styles(&widget.kind).len() > 1 {
        select_row(ui, y, word("menu_style"), DeskList::Style);
        y += STEP;
    }
    if matches!(widget.kind.as_str(), "clock" | "lyrics") {
        select_row(ui, y, word("menu_font"), DeskList::Font);
        y += STEP;
    }
    select_row(ui, y, word("menu_background"), DeskList::Background);
    y += STEP;
    if widget.kind == "clock" {
        let action = Action::Desk(Desk::ToggleDepth(index));
        switch(ui, x, y, word("depth"), widget.depth, action);
        y += STEP;
        if let Some(note) = note {
            ui.p.text(
                word(note),
                Rect::new(x, y - 5.0, INNER, 32.0),
                TextStyle::new(11.5).weight(500.0).wrap(),
                ui.pal.primary,
            );
            y += 32.0;
        }
        if widget.shows("date") {
            let action = Action::Desk(Desk::ToggleDate(index));
            switch(ui, x, y, word("date_free"), widget.date_free, action);
            y += STEP;
        }
    }
    y = colour(ui, x, y + 3.0, index, widget) + 10.0;
    // A clock behind the wallpaper's subject stays flat, as the wallpaper.
    if !widget.in_depth() {
        y = section(ui, x, y, word("menu_tilt"));
        let ways: [(&str, [i32; 5], f32, Turn); 2] = [
            ("tilt_x", [-26, -14, 0, 14, 26], widget.tilt, Desk::SetTilt),
            (
                "tilt_y",
                [-22, -12, 0, 12, 22],
                widget.tilt_y,
                Desk::SetTiltY,
            ),
        ];
        for (name, degrees, now, set) in ways {
            label(ui, x, y, word(name));
            let track = Rect::new(x + NAMES, y, INNER - NAMES, ROW);
            let items = degrees.map(|d| {
                (
                    format!("{d}°"),
                    (now - d as f32).abs() < 0.5,
                    Action::Desk(set(index, d)),
                )
            });
            segments(ui, track, items);
            y += STEP;
        }
    }
    let parts: &[(&str, bool)] = WIDGET_PARTS
        .iter()
        .find(|(k, _)| *k == widget.kind)
        .map_or(&[], |(_, parts)| parts);
    if !parts.is_empty() {
        label(ui, x, y, word("menu_show"));
        let left = x + NAMES;
        let mut cx = left;
        for (part, _) in parts {
            let name = word(part);
            let style = TextStyle::new(12.0).weight(600.0);
            let w = ui.p.measure(name, style).0 + 20.0;
            if cx > left && cx + w > x + INNER {
                cx = left;
                y += ROW + 5.0;
            }
            chip(
                ui,
                Rect::new(cx, y, w, ROW),
                name,
                widget.shows(part),
                Action::Desk(Desk::TogglePart(index, (*part).to_string())),
            );
            cx += w + 5.0;
        }
        y += STEP;
    }
    (ends(ui, x, y + 3.0, index), open)
}

fn label(ui: &mut Ui, x: f32, y: f32, name: &str) {
    ui.p.text(
        name,
        Rect::new(x, y, NAMES - 8.0, ROW),
        TextStyle::new(12.5).weight(600.0),
        ui.pal.on_surface_variant,
    );
}

fn section(ui: &mut Ui, x: f32, y: f32, name: &str) -> f32 {
    ui.p.text(
        &name.to_uppercase(),
        Rect::new(x, y, INNER, 16.0),
        TextStyle::new(10.0).weight(700.0),
        ui.pal.on_surface_variant,
    );
    y + 20.0
}

/// A named control showing the chosen one of a list, which a press opens.
#[allow(clippy::too_many_arguments)]
fn select(
    ui: &mut Ui,
    x: f32,
    y: f32,
    name: &str,
    list: DeskList,
    index: usize,
    widget: &Widget,
    view: DeskView,
) -> Rect {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    label(ui, x, y, name);
    let r = Rect::new(x + NAMES, y, INNER - NAMES, ROW);
    let all = choices(list, index, widget);
    let at = all.iter().position(|(_, chosen, ..)| *chosen);
    let open = view.list == Some(list);
    ui.p.rect(r, 10.0 * rounding, p.on_surface.with_alpha(0.09));
    if open {
        ui.p.outline(r, 10.0 * rounding, 1.4, p.primary);
    }
    let action = if open {
        Desk::CloseList
    } else {
        // Opened with the chosen one in sight.
        Desk::OpenList(list, ((at.unwrap_or(0) as f32 - 3.0) * ITEM) as i32)
    };
    ui.button(r, 10.0 * rounding, p.on_surface, Action::Desk(action));
    let (shown, face) = at.map_or(("—", ""), |i| (all[i].0.as_str(), all[i].3.as_str()));
    ui.p.text(
        shown,
        Rect::new(r.x + 11.0, r.y, r.w - 34.0, r.h),
        TextStyle::new(12.5).weight(600.0).face(face),
        p.on_surface,
    );
    chevron(ui, r.right() - 15.0, r.y + r.h / 2.0, open);
    r
}

fn chevron(ui: &mut Ui, cx: f32, cy: f32, up: bool) {
    let c = ui.pal.on_surface_variant;
    let d = if up { -2.0 } else { 2.0 };
    ui.p.line((cx - 4.0, cy - d), (cx, cy + d), 1.6, c);
    ui.p.line((cx, cy + d), (cx + 4.0, cy - d), 1.6, c);
}

/// A named on/off switch.
fn switch(ui: &mut Ui, x: f32, y: f32, name: &str, on: bool, action: Action) {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    ui.p.text(
        name,
        Rect::new(x, y, INNER - 52.0, ROW),
        TextStyle::new(12.5).weight(600.0),
        p.on_surface_variant,
    );
    let r = Rect::new(x + INNER - 42.0, y + 2.0, 42.0, 24.0);
    let (track, knob) = if on {
        (p.primary, p.on_primary)
    } else {
        (p.on_surface.with_alpha(0.16), p.on_surface_variant)
    };
    ui.p.rect(r, 12.0, track);
    let cx = if on { r.right() - 12.0 } else { r.x + 12.0 };
    ui.p.circle(cx, r.y + 12.0, if on { 8.5 } else { 7.0 }, knob);
    // The whole row answers.
    let row = Rect::new(x - 6.0, y, INNER + 12.0, ROW);
    ui.button(row, 10.0 * rounding, p.on_surface, action);
}

/// A few short choices side by side in one track.
fn segments(ui: &mut Ui, r: Rect, items: [(String, bool, Action); 5]) {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    ui.p.rect(r, 10.0 * rounding, p.on_surface.with_alpha(0.09));
    let w = r.w / items.len() as f32;
    for (n, (name, chosen, action)) in items.into_iter().enumerate() {
        let cell = Rect::new(r.x + n as f32 * w, r.y, w, r.h);
        let fg = if chosen { p.on_primary } else { p.on_surface };
        if chosen {
            ui.p.rect(cell.inset(2.0), 8.0 * rounding, p.primary);
        }
        ui.button(cell, 10.0 * rounding, fg, action);
        let style = TextStyle::new(11.5).weight(600.0).center();
        ui.p.text(&name, cell, style, fg);
    }
}

fn chip(ui: &mut Ui, r: Rect, name: &str, chosen: bool, action: Action) {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    let (bg, fg) = if chosen {
        (p.primary, p.on_primary)
    } else {
        (p.on_surface.with_alpha(0.09), p.on_surface)
    };
    ui.p.rect(r, 10.0 * rounding, bg);
    ui.button(r, 10.0 * rounding, fg, action);
    let style = TextStyle::new(12.0).weight(600.0).center();
    ui.p.text(name, r, style, fg);
}

/// The designed size again, and removing the widget. Returns the y below.
fn ends(ui: &mut Ui, x: f32, y: f32, index: usize) -> f32 {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    let style = TextStyle::new(12.0).weight(600.0);
    let remove = text().desk_remove;
    let remove_w = ui.p.measure(remove, style).0 + 24.0;
    let size = Rect::new(x, y, INNER - remove_w - 6.0, 30.0);
    let action = Action::Desk(Desk::ResetSize(index));
    chip(ui, size, word("reset_size"), false, action);
    let r = Rect::new(x + INNER - remove_w, y, remove_w, 30.0);
    ui.p.rect(r, 10.0 * rounding, p.error.with_alpha(0.9));
    ui.button(
        r,
        10.0 * rounding,
        p.on_error,
        Action::Desk(Desk::Remove(index)),
    );
    ui.p.text(remove, r, style.center(), p.on_error);
    y + 30.0
}

// ---- colour --------------------------------------------------------------

/// The wheel of every colour, with the theme's own and the brightness beside
/// it. Returns the y below.
fn colour(ui: &mut Ui, x: f32, y: f32, index: usize, widget: &Widget) -> f32 {
    let p = *ui.pal;
    let roles = [
        ("primary", p.primary),
        ("secondary", p.secondary),
        ("tertiary", p.tertiary),
    ];
    let now = norbanner_config::parse_hex(&widget.color).map_or_else(
        || {
            roles
                .iter()
                .find(|(key, _)| widget.color == *key)
                .map_or(p.primary, |(_, c)| *c)
        },
        Color::from_u32,
    );
    let (hue, sat, value) = to_hsv(now);

    let wheel = Rect::new(x, y, WHEEL, WHEEL);
    let (cx, cy) = wheel.center();
    let radius = WHEEL / 2.0;
    let (key, image) = wheel_picture((WHEEL * ui.p.dpi_scale()).ceil() as u32);
    ui.p.image(key, &image, wheel, radius);
    // As dark as the colour is, so the point on it looks like the colour.
    let shade = Color::rgba(0.0, 0.0, 0.0, 1.0 - value);
    ui.p.circle(cx, cy, radius, shade);
    ui.p.outline(wheel, radius, 1.0, p.on_surface.with_alpha(0.2));
    let reach = sat * (radius - 7.0);
    let turn = hue * TAU;
    knob(ui, cx + turn.cos() * reach, cy + turn.sin() * reach, now);
    ui.hits.push(Hit {
        rect: wheel,
        kind: HitKind::ColorWheel(index, value.max(DARKEST)),
    });

    let left = wheel.right() + 16.0;
    let w = x + INNER - left;
    let small = TextStyle::new(11.5).weight(600.0);
    ui.p.text(
        word("color_theme"),
        Rect::new(left, y, w, 16.0),
        small,
        p.on_surface_variant,
    );
    for (n, (key, c)) in roles.into_iter().enumerate() {
        let r = Rect::new(left + 2.0 + n as f32 * 35.0, y + 21.0, 26.0, 26.0);
        let (dx, dy) = r.center();
        if widget.color == key {
            ui.p.circle(dx, dy, 15.5, p.on_surface);
        }
        ui.p.circle(dx, dy, 13.0, c);
        ui.p.outline(r, 13.0, 1.0, p.on_surface.with_alpha(0.25));
        ui.click(r, Action::Desk(Desk::SetColor(index, key.into())));
    }
    ui.p.text(
        word("color_light"),
        Rect::new(left, y + 58.0, w, 16.0),
        small,
        p.on_surface_variant,
    );
    let track = Rect::new(left, y + 79.0, w, 14.0);
    let (r, g, b) = from_hsv(hue, sat, 1.0);
    ui.p.rect_gradient(
        track,
        7.0,
        Color::rgba(r * DARKEST, g * DARKEST, b * DARKEST, 1.0),
        Color::rgba(r, g, b, 1.0),
    );
    ui.p.outline(track, 7.0, 1.0, p.on_surface.with_alpha(0.2));
    let along = ((value - DARKEST) / (1.0 - DARKEST)).clamp(0.0, 1.0);
    let kx = track.x + 7.0 + along * (track.w - 14.0);
    knob(ui, kx, track.y + 7.0, now);
    ui.hits.push(Hit {
        rect: Rect::new(track.x, track.y - 5.0, track.w, 24.0),
        kind: HitKind::ColorShade(index, hue, sat),
    });
    ui.p.text(
        &format!("#{}", now.hex()),
        Rect::new(left, y + WHEEL - 20.0, w, 18.0),
        TextStyle::new(12.0).weight(600.0),
        p.on_surface,
    );
    y + WHEEL
}

/// The point on the wheel or the slider, in its colour.
fn knob(ui: &mut Ui, x: f32, y: f32, c: Color) {
    ui.p.circle(x, y, 9.0, Color::rgba(0.0, 0.0, 0.0, 0.35));
    ui.p.circle(x, y, 8.0, Color::rgba(1.0, 1.0, 1.0, 1.0));
    ui.p.circle(x, y, 5.5, c.with_alpha(1.0));
}

/// The colour (`#rrggbb`) under (`x`, `y`) on the wheel `r`, at brightness
/// `value`; past its edge, the edge's.
pub fn wheel_colour(r: Rect, x: f32, y: f32, value: f32) -> String {
    let (cx, cy) = r.center();
    let (dx, dy) = (x - cx, y - cy);
    let sat = (dx.hypot(dy) / (r.w / 2.0 - 7.0)).min(1.0);
    let hue = (dy.atan2(dx) / TAU).rem_euclid(1.0);
    hex(from_hsv(hue, sat, value))
}

/// The colour the brightness slider `r` gives at `x`.
pub fn shade_colour(r: Rect, x: f32, hue: f32, sat: f32) -> String {
    let along = ((x - r.x - 7.0) / (r.w - 14.0)).clamp(0.0, 1.0);
    hex(from_hsv(hue, sat, DARKEST + along * (1.0 - DARKEST)))
}

fn hex((r, g, b): (f32, f32, f32)) -> String {
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// Hue, saturation and value, each 0–1.
fn to_hsv(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let spread = max - c.r.min(c.g).min(c.b);
    if max <= 0.0 || spread <= 0.0 {
        return (0.0, 0.0, max);
    }
    let turn = if max == c.r {
        (c.g - c.b) / spread
    } else if max == c.g {
        (c.b - c.r) / spread + 2.0
    } else {
        (c.r - c.g) / spread + 4.0
    };
    ((turn / 6.0).rem_euclid(1.0), spread / max, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let channel = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    (channel(5.0), channel(3.0), channel(1.0))
}

thread_local! {
    /// The wheel as a picture, and how many pixels across it was made.
    static PICTURE: std::cell::RefCell<Option<(u32, std::sync::Arc<IconImage>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The wheel at full brightness, `size` pixels across, and its key.
fn wheel_picture(size: u32) -> (u64, std::sync::Arc<IconImage>) {
    let key = state::image_key(&format!("colour-wheel:{size}"));
    let image = PICTURE.with_borrow_mut(|made| match made {
        Some((of, image)) if *of == size => image.clone(),
        _ => {
            let radius = size as f32 / 2.0;
            let mut bgra = Vec::with_capacity((size * size * 4) as usize);
            for py in 0..size {
                for px in 0..size {
                    let (dx, dy) = (px as f32 + 0.5 - radius, py as f32 + 0.5 - radius);
                    // Full strength where the knob can reach, as it picks.
                    let sat = (dx.hypot(dy) / (radius * (1.0 - 14.0 / WHEEL))).min(1.0);
                    let hue = (dy.atan2(dx) / TAU).rem_euclid(1.0);
                    let (r, g, b) = from_hsv(hue, sat, 1.0);
                    bgra.extend([b, g, r, 1.0].map(|v| (v * 255.0).round() as u8));
                }
            }
            let image = std::sync::Arc::new(IconImage {
                width: size,
                height: size,
                bgra,
            });
            *made = Some((size, image.clone()));
            image
        }
    });
    (key, image)
}

// ---- open list -----------------------------------------------------------

/// The open list, over everything, beside the control it belongs to.
#[allow(clippy::too_many_arguments)]
fn popup(
    ui: &mut Ui,
    bounds: Rect,
    area: Rect,
    index: usize,
    widget: &Widget,
    list: DeskList,
    select: Rect,
    view: DeskView,
) {
    let p = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    let all = choices(list, index, widget);
    let content = all.len() as f32 * ITEM;
    let edge = 6.0;
    // Under its control, or above when there is more room there.
    let below = area.bottom() - select.bottom() - 4.0;
    let above = select.y - 4.0 - area.y;
    let down = below >= above || below >= content + edge * 2.0;
    let room = if down { below } else { above };
    let h = (content + edge * 2.0).min(room.min(340.0)).max(ITEM * 2.0);
    let y = if down {
        select.bottom() + 4.0
    } else {
        select.y - 4.0 - h
    };
    let r = Rect::new(select.x, y, select.w, h);
    ui.p.glow(r, 14.0 * rounding, Color::rgba(0.0, 0.0, 0.0, 0.5), 14.0);
    liquid_glass(ui, r, 14.0 * rounding, bounds);
    ui.p.rect(r, 14.0 * rounding, p.surface_container_high.fade(0.96));
    ui.p.outline(r, 14.0 * rounding, 1.0, p.on_surface.with_alpha(0.12));
    // Between two choices nothing happens, and nothing under it answers.
    ui.click(r, Action::Desk(Desk::ScrollList(0)));
    let window = Rect::new(r.x, r.y + edge, r.w, r.h - edge * 2.0);
    let hidden = (content - window.h).max(0.0);
    let scroll = view.list_scroll.clamp(0.0, hidden);
    let most = hidden.ceil() as i32;
    ui.scroll(r, Action::Desk(Desk::ScrollList(most)));
    ui.p.clip(window);
    for (n, (name, chosen, action, face)) in all.into_iter().enumerate() {
        let row = Rect::new(
            r.x + edge,
            window.y - scroll + n as f32 * ITEM,
            r.w - edge * 2.0 - 4.0,
            ITEM,
        );
        let hit = Hit {
            rect: row,
            kind: HitKind::Click(action),
        };
        let Some(hit) = within(hit, window) else {
            continue;
        };
        let fg = if chosen { p.on_primary } else { p.on_surface };
        if chosen {
            ui.p.rect(row, 9.0 * rounding, p.primary);
        }
        ui.state_layer(hit.rect, 9.0 * rounding, fg);
        ui.hits.push(hit);
        ui.p.text(
            &name,
            Rect::new(row.x + 9.0, row.y, row.w - 14.0, row.h),
            TextStyle::new(12.5).weight(600.0).face(&face),
            fg,
        );
    }
    ui.p.unclip();
    thumb(ui, window, scroll, hidden);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_wheel() {
        for rgb in [
            0xff_6b6b, 0x1d_d1a1, 0x54_a0ff, 0xff_ffff, 0x22_2f3e, 0xfe_ca57,
        ] {
            let (h, s, v) = to_hsv(Color::from_u32(rgb));
            assert_eq!(hex(from_hsv(h, s, v)), format!("#{rgb:06x}"));
        }
    }

    #[test]
    fn the_wheel_gives_what_it_shows() {
        let r = Rect::new(10.0, 20.0, WHEEL, WHEEL);
        let (cx, cy) = r.center();
        assert_eq!(wheel_colour(r, cx, cy, 1.0), "#ffffff");
        // Red to the right, even past the edge; a third of a turn on, green.
        assert_eq!(wheel_colour(r, cx + 300.0, cy, 1.0), "#ff0000");
        let third = TAU / 3.0;
        let green = wheel_colour(r, cx + third.cos() * 90.0, cy + third.sin() * 90.0, 1.0);
        assert_eq!(green, "#00ff00");
    }

    #[test]
    fn the_slider_never_loses_the_hue() {
        let r = Rect::new(0.0, 0.0, 100.0, 24.0);
        assert_eq!(shade_colour(r, 500.0, 0.0, 1.0), "#ff0000");
        assert_ne!(shade_colour(r, -500.0, 0.0, 1.0), "#000000");
    }

    #[test]
    fn what_is_scrolled_away_cannot_be_pressed() {
        let window = Rect::new(0.0, 100.0, 200.0, 100.0);
        let at = |y: f32| {
            let hit = Hit {
                rect: Rect::new(0.0, y, 50.0, 30.0),
                kind: HitKind::Click(Action::Desk(Desk::CloseList)),
            };
            within(hit, window).map(|hit| hit.rect)
        };
        assert_eq!(at(60.0), None);
        assert_eq!(at(210.0), None);
        assert_eq!(at(90.0), Some(Rect::new(0.0, 100.0, 50.0, 20.0)));
        assert_eq!(at(150.0), Some(Rect::new(0.0, 150.0, 50.0, 30.0)));
    }
}
