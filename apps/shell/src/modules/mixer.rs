//! The volume mixer: a bubble out of the volume slider's side, toward the
//! screen's middle, opened by the button under the sliders.
//!
//! It is a compact control centre: a header with the mixer's badge, its
//! name and how many apps it lists; apps on a two-column grid of cards
//! (icon, name, an explicit mute button, a fader and its value); then the
//! speakers, spatial sound, the microphones, the microphone test and a
//! shortcut to Windows' sound settings.
//!
//! The drawing is deliberately light: no stacked glows or gradients per
//! row, so a frame with the mixer open stays cheap. Shading comes from the
//! theme's surfaces, with the accent kept for state and controls.

use argentwin_core::geom::Rect;
use argentwin_shell::audio_devices::Device;
use argentwin_theme::Color;

use crate::{
    actions::Action,
    icons,
    render::paint::TextStyle,
    state::MixerEntry,
    strings::word,
    tokens::Tokens,
    ui::{Ctx, Slider, Ui},
};

/// The most apps it lists.
const MAX_ROWS: usize = 8;

/// The most devices of each kind it lists.
const MAX_DEVICES: usize = 5;

/// The microphone meter's segments.
const METER_SEGMENTS: usize = 18;

/// App cards per row.
const COLUMNS: usize = 2;

fn width(t: &Tokens) -> f32 {
    t.osd_slider_width * 29.0
}

fn pad(t: &Tokens) -> f32 {
    t.spacing.large
}

fn header_height(t: &Tokens) -> f32 {
    t.icon.large * 1.8
}

/// A section's title ("APLICACIONES", "SALIDA", "ENTRADA").
fn section_height(t: &Tokens) -> f32 {
    t.font.smaller * 1.7
}

/// An app's card.
fn card_height(t: &Tokens) -> f32 {
    // Tall enough for the icon, the controls and their spacing at any font
    // scale the user picks.
    let content = t.icon.small * 1.2 + 5.0 + t.font.smaller * 1.45;
    (content + t.spacing.small * 2.0).max(t.osd_slider_width * 5.4)
}

fn card_gap(t: &Tokens) -> f32 {
    t.spacing.small
}

fn device_height(t: &Tokens) -> f32 {
    (t.osd_slider_width * 2.65).max(t.font.smaller * 2.1)
}

/// A device, spatial sound or sound settings row.
fn action_height(t: &Tokens) -> f32 {
    t.font.smaller * 1.9
}

/// The microphone test's row.
fn mic_height(t: &Tokens) -> f32 {
    t.font.smaller * 2.4
}

fn app_rows(count: usize) -> usize {
    count.min(MAX_ROWS).div_ceil(COLUMNS).max(1)
}

fn apps_height(count: usize, t: &Tokens) -> f32 {
    let rows = app_rows(count) as f32;
    rows * card_height(t) + (rows - 1.0) * card_gap(t)
}

pub fn size(ctx: &Ctx) -> (f32, f32) {
    let t = ctx.t;
    let apps = apps_height(ctx.state.mixer.len(), t);
    let outputs = ctx.state.outputs.len().min(MAX_DEVICES) as f32;
    let inputs = ctx.state.inputs.len().min(MAX_DEVICES) as f32;
    let body = header_height(t)
        + t.spacing.medium
        + section_height(t)
        + apps
        + t.spacing.large
        + section_height(t)
        + outputs * device_height(t)
        + action_height(t)
        + t.spacing.small
        + section_height(t)
        + inputs * device_height(t)
        + mic_height(t)
        + action_height(t);
    (width(t) + pad(t) * 2.0, body + pad(t) * 2.0)
}

pub fn draw(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let area = rect.inset(pad(&t));
    let mut y = area.y;

    header(ui, Rect::new(area.x, y, area.w, header_height(&t)));
    y += header_height(&t) + t.spacing.medium;

    let apps: Vec<MixerEntry> = ui.state.mixer.iter().take(MAX_ROWS).cloned().collect();
    let grid_h = apps_height(ui.state.mixer.len(), &t);
    section(
        ui,
        Rect::new(area.x, y, area.w, section_height(&t)),
        word("mixer_apps"),
    );
    y += section_height(&t);
    apps_grid(ui, Rect::new(area.x, y, area.w, grid_h), &apps);
    y += grid_h + t.spacing.large;

    section(
        ui,
        Rect::new(area.x, y, area.w, section_height(&t)),
        word("audio_output"),
    );
    y += section_height(&t);
    let outputs: Vec<Device> = ui.state.outputs.iter().take(MAX_DEVICES).cloned().collect();
    for device in &outputs {
        device_line(
            ui,
            Rect::new(area.x, y, area.w, device_height(&t)),
            device,
            icons::SPEAKER,
        );
        y += device_height(&t);
    }
    link_line(
        ui,
        Rect::new(area.x, y, area.w, action_height(&t)),
        icons::SPATIAL_AUDIO,
        word("spatial_sound"),
        Action::OpenSpatialSound,
    );
    y += action_height(&t) + t.spacing.small;

    section(
        ui,
        Rect::new(area.x, y, area.w, section_height(&t)),
        word("audio_input"),
    );
    y += section_height(&t);
    let inputs: Vec<Device> = ui.state.inputs.iter().take(MAX_DEVICES).cloned().collect();
    for device in &inputs {
        device_line(
            ui,
            Rect::new(area.x, y, area.w, device_height(&t)),
            device,
            icons::MIC,
        );
        y += device_height(&t);
    }
    mic_test(ui, Rect::new(area.x, y, area.w, mic_height(&t)));
    y += mic_height(&t);
    link_line(
        ui,
        Rect::new(area.x, y, area.w, action_height(&t)),
        icons::SETTINGS,
        word("sound_settings"),
        Action::OpenSoundSettings,
    );
}

/// The header: the mixer's badge, its name and how many apps it lists, with
/// a close button.
fn header(ui: &mut Ui, head: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = head.h * 0.78;
    let badge = Rect::new(head.x, head.y + (head.h - side) / 2.0, side, side);
    ui.p.rect_gradient(badge, side * 0.34, pal.primary, pal.tertiary);
    let (bx, by) = badge.center();
    tune_glyph(ui, bx, by, side * 0.46, pal.on_primary);

    let close_side = (t.icon.large * 1.05).max(30.0);
    let close = Rect::new(
        head.right() - close_side,
        head.y + (head.h - close_side) / 2.0,
        close_side,
        close_side,
    );
    let close_hovered = ui.hovered(close);
    if close_hovered {
        ui.p.rect(close, close_side / 2.0, pal.on_surface.with_alpha(0.08));
    }
    ui.click(close, Action::ToggleMixer);
    let (cx, cy) = close.center();
    ui.p.icon(
        icons::CLOSE,
        cx,
        cy,
        t.icon.small * 0.72,
        0.0,
        if close_hovered {
            pal.on_surface
        } else {
            pal.on_surface_variant
        },
    );

    let text_x = badge.right() + t.spacing.medium;
    let text_w = (close.x - t.spacing.small - text_x).max(0.0);
    ui.p.text(
        word("volume_mixer"),
        Rect::new(text_x, head.y + head.h * 0.05, text_w, head.h * 0.57),
        TextStyle::new(t.font.normal * 1.06).weight(730.0),
        pal.on_surface,
    );
    let count = ui.state.mixer.len().min(MAX_ROWS);
    let subtitle = format!(
        "{count} {}",
        if count == 1 {
            word("mixer_one_app")
        } else {
            word("mixer_apps")
        }
    );
    ui.p.text(
        &subtitle,
        Rect::new(text_x, head.y + head.h * 0.56, text_w, head.h * 0.36),
        TextStyle::new(t.font.smaller * 0.72).weight(540.0),
        pal.on_surface_variant,
    );
}

/// A section's title in small capitals, followed by a faint rule.
fn section(ui: &mut Ui, r: Rect, title: &str) {
    let t = *ui.t;
    let pal = *ui.pal;
    let style = TextStyle::new(t.font.smaller * 0.68).weight(800.0);
    let label = title.to_uppercase();
    let (tw, _) = ui.p.measure(&label, style);
    let (_, cy) = r.center();
    ui.p.text(
        &label,
        Rect::new(r.x + 1.0, r.y, tw + 8.0, r.h),
        style,
        pal.on_surface_variant,
    );
    let line_x = r.x + tw + t.spacing.medium;
    if line_x < r.right() {
        ui.p.rect(
            Rect::new(line_x, cy - 0.5, r.right() - line_x, 1.0),
            0.5,
            pal.on_surface.with_alpha(0.08),
        );
    }
}

fn apps_grid(ui: &mut Ui, area: Rect, apps: &[MixerEntry]) {
    let t = *ui.t;
    if apps.is_empty() {
        empty_card(ui, Rect::new(area.x, area.y, area.w, card_height(&t)));
        return;
    }
    let height = card_height(&t);
    let gap = card_gap(&t);
    let half = (area.w - gap) / 2.0;
    for (i, app) in apps.iter().enumerate() {
        let row = i / COLUMNS;
        let column = i % COLUMNS;
        // An odd last app takes the whole width: its name and fader get the
        // room the missing neighbour leaves.
        let wide = i + 1 == apps.len() && apps.len() % COLUMNS == 1;
        let (x, w) = if wide {
            (area.x, area.w)
        } else {
            (area.x + column as f32 * (half + gap), half)
        };
        let card = Rect::new(x, area.y + row as f32 * (height + gap), w, height);
        app_card(ui, card, app);
    }
}

fn empty_card(ui: &mut Ui, card: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let radius = t.rounding.large * 0.9;
    ui.p.rect(card, radius, pal.surface_container_highest.fade(0.28));
    ui.p.outline(card, radius, 1.0, pal.outline_variant.fade(0.18));
    let style = TextStyle::new(t.font.smaller * 0.80).weight(540.0);
    let text = word("mixer_empty");
    let (tw, _) = ui.p.measure(text, style);
    let icon_side = t.icon.small * 0.95;
    let gap = t.spacing.small;
    let total = icon_side + gap + tw;
    let (_, cy) = card.center();
    let start = card.x + (card.w - total) / 2.0;
    ui.p.icon(
        icons::MUSIC_NOTE,
        start + icon_side / 2.0,
        cy,
        icon_side,
        0.0,
        pal.on_surface_variant.with_alpha(0.6),
    );
    ui.p.text(
        text,
        Rect::new(start + icon_side + gap, card.y, tw + 3.0, card.h),
        style,
        pal.on_surface_variant,
    );
}

/// An app's card: its icon (which mutes it too), its name, a mute button, a
/// fader and the level.
fn app_card(ui: &mut Ui, card: Rect, app: &MixerEntry) {
    let t = *ui.t;
    let pal = *ui.pal;
    let muted = app.muted;
    let hovered = ui.hovered(card);
    let radius = t.rounding.large * 0.9;
    ui.p.rect(
        card,
        radius,
        pal.surface_container_highest
            .fade(if hovered { 0.62 } else { 0.34 }),
    );
    ui.p.outline(
        card,
        radius,
        1.0,
        pal.outline_variant.fade(if hovered { 0.52 } else { 0.20 }),
    );
    ui.scroll(card, Action::AppVolumeStep(app.id, 0));

    // A slim status stripe: accent while the app makes sound, red when
    // muted, quiet when the session is idle.
    let stripe = Rect::new(card.x + 4.0, card.y + card.h * 0.24, 3.0, card.h * 0.52);
    ui.p.rect(
        stripe,
        1.5,
        if muted {
            pal.error
        } else if app.active {
            pal.primary
        } else {
            pal.outline_variant.fade(0.75)
        },
    );

    let left = card.x + t.spacing.medium;
    let right = card.right() - t.spacing.medium;
    let icon_side = t.icon.small * 1.2;
    let control_side = t.font.smaller * 1.45;
    let gap = t.spacing.small;
    let between = 5.0;
    let content_h = icon_side + between + control_side;
    let top = card.y + (card.h - content_h) / 2.0;

    // The icon on its soft tile; a click mutes the app as well.
    let tile = Rect::new(left, top, icon_side, icon_side);
    let tile_hovered = ui.hovered(tile);
    ui.p.rect(
        tile,
        t.rounding.small * 1.5,
        if tile_hovered {
            pal.primary.with_alpha(0.24)
        } else if app.active && !muted {
            pal.primary.with_alpha(0.16)
        } else {
            pal.on_surface.with_alpha(0.07)
        },
    );
    ui.click(tile, Action::MixerMute(app.id));
    let side = icon_side * 0.66;
    let at = tile.centered(side, side);
    match &app.icon {
        Some(icon) => {
            let key = app.key;
            ui.p.faded(if muted { 0.45 } else { 1.0 }, |p| {
                p.image_fit(key, icon, at)
            });
        }
        None => {
            let (icx, icy) = at.center();
            ui.p.icon(
                icons::MUSIC_NOTE,
                icx,
                icy,
                side,
                1.0,
                if muted {
                    pal.on_surface_variant
                } else {
                    pal.primary
                },
            );
        }
    }

    let name_x = tile.right() + gap;
    let name_w = (right - name_x).max(0.0);
    ui.p.text(
        &app.name,
        Rect::new(name_x, top - 1.0, name_w, icon_side + 2.0),
        TextStyle::new(t.font.smaller * 0.82).weight(if app.active && !muted {
            680.0
        } else {
            600.0
        }),
        if muted {
            pal.on_surface_variant
        } else {
            pal.on_surface
        },
    );

    // The controls under it: mute, fader and the value.
    let row_y = top + icon_side + between;
    let mute = Rect::new(left, row_y, control_side, control_side);
    let mute_hovered = ui.hovered(mute);
    let mute_radius = control_side / 2.0;
    ui.p.rect(
        mute,
        mute_radius,
        if muted {
            pal.error
        } else if mute_hovered {
            pal.on_surface.with_alpha(0.14)
        } else {
            pal.on_surface.with_alpha(0.06)
        },
    );
    if mute_hovered && !muted {
        ui.p.outline(mute, mute_radius, 1.0, pal.on_surface.with_alpha(0.14));
    }
    ui.click(mute, Action::MixerMute(app.id));
    let (mx, my) = mute.center();
    ui.p.icon(
        if muted {
            icons::VOLUME_OFF
        } else {
            icons::VOLUME_UP
        },
        mx,
        my,
        control_side * 0.62,
        if muted { 0.0 } else { 1.0 },
        if muted {
            pal.on_error
        } else {
            pal.on_surface_variant
        },
    );

    let pstyle = TextStyle::new(t.font.smaller * 0.72).weight(720.0).center();
    let (pct_w, _) = ui.p.measure("100%", pstyle);
    let pct = format!("{}%", (app.level * 100.0).round() as u32);
    let pct_rect = Rect::new(right - pct_w, row_y, pct_w, control_side);
    ui.p.text(
        &pct,
        pct_rect,
        pstyle,
        if muted || !app.active {
            pal.on_surface_variant
        } else {
            pal.on_surface
        },
    );

    let track_x = mute.right() + gap;
    let track_right = pct_rect.x - gap;
    let track_w = (track_right - track_x).max(20.0);
    let thick = t.osd_slider_width * 0.36;
    let (_, cy) = pct_rect.center();
    let track = Rect::new(track_x, cy - thick / 2.0, track_w, thick);
    ui.p.rect(track, thick / 2.0, pal.on_surface.with_alpha(0.11));

    let level = app.level.clamp(0.0, 1.0);
    let knob = thick * if hovered { 1.50 } else { 1.35 };
    let usable = (track.w - knob * 2.0).max(0.0);
    let kx = track.x + knob + usable * level;
    let fill_color = if muted { pal.outline } else { pal.primary };
    let fill_w = (kx - track.x).max(thick).min(track.w);
    ui.p.rect(
        Rect::new(track.x, track.y, fill_w, thick),
        thick / 2.0,
        fill_color,
    );
    // The knob is a small ring: a soft halo, the surface, then the accent.
    ui.p.circle(kx, cy, knob + 1.2, fill_color.with_alpha(0.20));
    ui.p.circle(kx, cy, knob, pal.surface);
    ui.p.circle(kx, cy, knob * 0.62, fill_color);

    // Grab anywhere along the fader's height.
    ui.hslider(
        Rect::new(track.x - 4.0, row_y, track.w + 8.0, control_side.max(24.0)),
        Slider::App(app.id),
    );
}

/// A sound device: its symbol tile, its name and a check on the default
/// one. A click on another makes it Windows' default.
fn device_line(ui: &mut Ui, line: Rect, device: &Device, glyph: char) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(line);
    let radius = t.rounding.medium * 1.15;
    if device.default {
        ui.p.rect(line, radius, pal.primary.with_alpha(0.10));
        ui.p.outline(line, radius, 1.0, pal.primary.with_alpha(0.20));
    } else if hovered {
        ui.p.rect(line, radius, pal.on_surface.with_alpha(0.055));
    }
    if !device.default {
        ui.click(line, Action::SetAudioDevice(device.id.clone()));
    }

    let dh = line.h;
    let side = dh * 0.64;
    let tile = Rect::new(
        line.x + t.spacing.small,
        line.y + (dh - side) / 2.0,
        side,
        side,
    );
    ui.p.rect(
        tile,
        side * 0.34,
        if device.default {
            pal.primary.with_alpha(0.18)
        } else if hovered {
            pal.on_surface.with_alpha(0.10)
        } else {
            pal.on_surface.with_alpha(0.06)
        },
    );
    let (cx, cy) = tile.center();
    ui.p.icon(
        glyph,
        cx,
        cy,
        side * 0.62,
        if device.default { 1.0 } else { 0.0 },
        if device.default {
            pal.primary
        } else if hovered {
            pal.on_surface
        } else {
            pal.on_surface_variant
        },
    );

    let text_x = tile.right() + t.spacing.small;
    let mark_r = dh * 0.24;
    let mark_cx = line.right() - t.spacing.medium - mark_r;
    let name_w = (mark_cx - mark_r - t.spacing.small - text_x).max(0.0);
    ui.p.text(
        &device.name,
        Rect::new(text_x, line.y, name_w, dh),
        TextStyle::new(t.font.smaller * 0.80).weight(if device.default { 660.0 } else { 520.0 }),
        if device.default || hovered {
            pal.on_surface
        } else {
            pal.on_surface_variant
        },
    );
    if device.default {
        ui.p.circle(mark_cx, cy, mark_r, pal.primary);
        ui.p.icon(
            icons::CHECK,
            mark_cx,
            cy,
            mark_r * 1.35,
            1.0,
            pal.on_primary,
        );
    } else {
        if hovered {
            ui.p.circle(mark_cx, cy, mark_r, pal.primary.with_alpha(0.12));
        }
        let ring = Rect::new(
            mark_cx - mark_r * 0.62,
            cy - mark_r * 0.62,
            mark_r * 1.24,
            mark_r * 1.24,
        );
        ui.p.outline(
            ring,
            mark_r * 0.62,
            1.5,
            if hovered {
                pal.primary
            } else {
                pal.outline_variant
            },
        );
    }
}

/// A compact link row (spatial sound, Windows' sound settings).
fn link_line(ui: &mut Ui, line: Rect, glyph: char, label: &str, action: Action) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(line);
    let radius = t.rounding.medium * 1.1;
    if hovered {
        ui.p.rect(line, radius, pal.on_surface.with_alpha(0.055));
    }
    ui.click(line, action);

    let dh = line.h;
    let side = dh * 0.68;
    let tile = Rect::new(
        line.x + t.spacing.small,
        line.y + (dh - side) / 2.0,
        side,
        side,
    );
    ui.p.rect(
        tile,
        side * 0.34,
        pal.on_surface.with_alpha(if hovered { 0.10 } else { 0.05 }),
    );
    let (cx, cy) = tile.center();
    ui.p.icon(
        glyph,
        cx,
        cy,
        side * 0.62,
        0.0,
        if hovered {
            pal.primary
        } else {
            pal.on_surface_variant
        },
    );

    let text_x = tile.right() + t.spacing.small;
    let ext = t.icon.small * 0.62;
    ui.p.text(
        label,
        Rect::new(
            text_x,
            line.y,
            line.right() - text_x - ext - t.spacing.small,
            dh,
        ),
        TextStyle::new(t.font.smaller * 0.78).weight(560.0),
        if hovered {
            pal.on_surface
        } else {
            pal.on_surface_variant
        },
    );
    ui.p.icon(
        icons::OPEN_IN_NEW,
        line.right() - ext / 2.0 - t.spacing.small,
        cy,
        ext,
        0.0,
        if hovered {
            pal.primary
        } else {
            pal.on_surface_variant.with_alpha(0.8)
        },
    );
}

/// The microphone test: a tonal button and, while it runs, a row of
/// segments that light up with the voice, warming toward the end.
fn mic_test(ui: &mut Ui, line: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let dh = line.h;
    let level = ui.state.mic_level;
    let on = level.is_some();
    let idle = word("mic_test");
    let live = word("mic_testing");
    let style = TextStyle::new(t.font.smaller * 0.76).weight(680.0);
    let (idle_w, _) = ui.p.measure(idle, style);
    let (live_w, _) = ui.p.measure(live, style);
    let icon = t.icon.small * 0.9;
    let button_h = dh * 0.82;
    // Wide enough for either label, so the meter never jumps when the test
    // starts.
    let button_w = icon + idle_w.max(live_w) + t.spacing.medium * 2.0 + t.spacing.small;
    let button = Rect::new(line.x, line.y + (dh - button_h) / 2.0, button_w, button_h);
    let radius = button_h / 2.0;
    let hovered = ui.hovered(button);
    if on {
        ui.p.rect_gradient(button, radius, pal.primary, pal.tertiary);
    } else if hovered {
        ui.p.rect(button, radius, pal.on_surface.with_alpha(0.10));
    } else {
        ui.p.rect(button, radius, pal.on_surface.with_alpha(0.055));
        ui.p.outline(button, radius, 1.0, pal.outline_variant.fade(0.35));
    }
    ui.click(button, Action::ToggleMicTest);
    let fg = if on { pal.on_primary } else { pal.primary };
    let (_, bcy) = button.center();
    let icon_x = button.x + t.spacing.medium + icon / 2.0;
    ui.p.icon(
        icons::MIC,
        icon_x,
        bcy,
        icon,
        if on { 1.0 } else { 0.0 },
        fg,
    );
    let label_x = icon_x + icon / 2.0 + t.spacing.small;
    ui.p.text(
        if on { live } else { idle },
        Rect::new(
            label_x,
            button.y,
            button.right() - label_x - t.spacing.small,
            button.h,
        ),
        style,
        fg,
    );

    // The meter: segments beside the button.
    let x = button.right() + t.spacing.medium;
    let w = line.right() - x;
    if w < 24.0 {
        return;
    }
    let gap = 2.0;
    let seg_w = ((w - gap * (METER_SEGMENTS as f32 - 1.0)) / METER_SEGMENTS as f32).max(1.0);
    let seg_h = dh * 0.34;
    let top = line.y + (dh - seg_h) / 2.0;
    // Voices peak low: the square root spreads them over the meter.
    let shown = level.map_or(0.0, |l| l.clamp(0.0, 1.0).sqrt());
    let lit = (shown * METER_SEGMENTS as f32).round() as usize;
    for i in 0..METER_SEGMENTS {
        let along = i as f32 / (METER_SEGMENTS as f32 - 1.0);
        let r = Rect::new(x + i as f32 * (seg_w + gap), top, seg_w, seg_h);
        let colour = if i < lit {
            // Accent first, then the tertiary colour, red at the very end.
            if along > 0.84 {
                pal.error
            } else if along > 0.56 {
                pal.tertiary
            } else {
                pal.primary
            }
        } else {
            pal.on_surface.with_alpha(0.10)
        };
        ui.p.rect(r, seg_w.min(seg_h) / 2.0, colour);
    }
}

/// The mixer button's symbol: three small sliders at different levels.
pub fn tune_glyph(ui: &mut Ui, cx: f32, cy: f32, size: f32, c: Color) {
    let gap = size * 0.32;
    let h = size * 0.8;
    for (k, level) in [0.35_f32, 0.75, 0.5].into_iter().enumerate() {
        let x = cx + (k as f32 - 1.0) * gap;
        let top = cy - h / 2.0;
        ui.p.line((x, top), (x, top + h), size * 0.09, c.with_alpha(0.55));
        let ky = top + h * (1.0 - level);
        ui.p.circle(x, ky, size * 0.13, c);
    }
}
