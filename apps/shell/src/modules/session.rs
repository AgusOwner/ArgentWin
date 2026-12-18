//! The control centre beside the user's picture in the bar: the Wi-Fi and
//! what plays as two large cards, the brightness and the volume to slide,
//! capture, mute, Bluetooth and Settings as tiles, a timer, and the session
//! buttons (lock, sleep, restart, shut down; signing out by the name).
//!
//! It is designed at one size, in units of `unit`, and shrinks as a whole on
//! a screen too short for it, so it fits whichever side the bar is on.

use std::time::Duration;

use norbanner_core::geom::Rect;
use norbanner_shell::{session::Action as SessionAction, status::Network};
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    media::Control,
    modules::{
        bar::{equalizer, network_icon, pulsing_avatar, volume_icon},
        wifi::spin,
    },
    render::paint::TextStyle,
    state::image_key,
    strings::{text, word},
    ui::{Ctx, Slider, Ui},
};

/// What the keyboard moves over, in order.
pub const BUTTONS: [(SessionAction, char); 5] = [
    (SessionAction::Lock, icons::LOCK),
    (SessionAction::Sleep, icons::BEDTIME),
    (SessionAction::Reboot, icons::RESTART_ALT),
    (SessionAction::Shutdown, icons::POWER_SETTINGS_NEW),
    (SessionAction::Logout, icons::LOGOUT),
];

/// The timer's quick choices, in minutes.
const MINUTES: [u32; 6] = [1, 5, 10, 15, 30, 60];

#[derive(Default)]
pub struct SessionState {
    /// The session button the keyboard is on; none until an arrow is
    /// pressed, so Enter alone never ends the session.
    pub focused: Option<usize>,
}

impl SessionState {
    pub fn move_focus(&mut self, delta: i32) {
        let n = BUTTONS.len() as i32;
        let next = match self.focused {
            Some(at) => (at as i32 + delta).rem_euclid(n),
            None if delta < 0 => n - 1,
            None => 0,
        };
        self.focused = Some(next as usize);
    }
}

// The design, in units.
const PAD: f32 = 14.0;
const GAP: f32 = 10.0;
const WIDE: f32 = 348.0;
const HEAD: f32 = 34.0;
const CARDS: f32 = 138.0;
const SLIDERS: f32 = 152.0;
const TIMER: f32 = 100.0;
const ENDS: f32 = 64.0;
const ROUND: f32 = 24.0;
const WIDTH: f32 = WIDE + PAD * 2.0;
const HEIGHT: f32 = PAD * 2.0 + HEAD + CARDS + SLIDERS + TIMER + ENDS + GAP * 4.0;

/// The panel's size in a hole `room` high.
pub fn size(ui: &Ctx, room: f32) -> (f32, f32) {
    // The design is at 100 %, as the text's tokens are.
    let density = ui.t.bar_inner / 44.0;
    let text = ui.t.font.small / (11.0 * 4.0 / 3.0);
    let wanted = text.clamp(density * 0.85, density * 1.4);
    let unit = wanted.min(((room - 12.0) / HEIGHT).max(0.4));
    (WIDTH * unit, HEIGHT * unit)
}

/// A card's ground: lit in the accent, or the panel's own layer; a thin
/// bright edge makes it a pane of glass.
fn card(ui: &mut Ui, r: Rect, u: f32, radius: f32, lit: Option<Color>) {
    match lit {
        Some(colour) => ui.p.rect(r, radius, colour),
        None => ui.p.rect(r, radius, ui.layer),
    }
    if ui.p.glass.is_some() {
        ui.p.outline(
            r.inset(0.5),
            radius,
            1.0_f32.min(u),
            Color::rgba(1.0, 1.0, 1.0, if is_dark(ui) { 0.14 } else { 0.55 }),
        );
    }
}

fn is_dark(ui: &Ui) -> bool {
    let s = ui.pal.surface;
    0.2126 * s.r + 0.7152 * s.g + 0.0722 * s.b < 0.5
}

/// A round switch with its icon: filled while on.
#[allow(clippy::too_many_arguments)]
fn switch(ui: &mut Ui, cx: f32, cy: f32, side: f32, glyph: char, on: bool, action: Action) {
    let pal = *ui.pal;
    let r = Rect::new(cx - side / 2.0, cy - side / 2.0, side, side);
    let (fill, ink) = if on {
        (pal.primary, pal.on_primary)
    } else {
        (pal.on_surface.with_alpha(0.12), pal.on_surface)
    };
    ui.p.circle(cx, cy, side / 2.0, fill);
    ui.button(r, side / 2.0, ink, action);
    ui.p.icon(glyph, cx, cy, side * 0.56, 1.0, ink);
}

/// The panel.
pub fn draw(ui: &mut Ui, rect: Rect, session: &SessionState, monitor: isize) {
    let u = rect.w / WIDTH;
    let area = rect.inset(PAD * u);
    let half = (area.w - GAP * u) / 2.0;
    let mut y = area.y;
    let mut row = |h: f32| {
        let r = Rect::new(area.x, y, area.w, h * u);
        y += (h + GAP) * u;
        r
    };
    let left = |r: Rect| Rect::new(r.x, r.y, half, r.h);
    let right = |r: Rect| Rect::new(r.right() - half, r.y, half, r.h);

    header(ui, row(HEAD), u, session);
    let r = row(CARDS);
    wifi(ui, left(r), u);
    playing(ui, right(r), u);
    let r = row(SLIDERS);
    levels(ui, left(r), u, monitor);
    tiles(ui, right(r), u);
    timer(ui, row(TIMER), u);
    ends(ui, row(ENDS), u, session);
}

/// Who is signed in, and signing out at its end.
fn header(ui: &mut Ui, r: Rect, u: f32, session: &SessionState) {
    let pal = *ui.pal;
    let side = r.h * 0.9;
    let picture = Rect::new(r.x + 4.0 * u, r.y + (r.h - side) / 2.0, side, side);
    match ui.state.avatar.clone() {
        Some(image) => pulsing_avatar(ui, picture, &image, (pal.primary, pal.tertiary), false),
        None => {
            let (cx, cy) = picture.center();
            ui.p.icon(icons::ACCOUNT_CIRCLE, cx, cy, side, 1.0, pal.primary);
        }
    }
    let out = Rect::new(r.right() - side - 4.0 * u, picture.y, side, side);
    let x = picture.right() + 11.0 * u;
    ui.p.text(
        &ui.state.user_name,
        Rect::new(x, r.y, (out.x - x - 8.0 * u).max(0.0), r.h),
        TextStyle::new(16.0 * u).weight(700.0),
        pal.on_surface,
    );
    let focused = session.focused == Some(4);
    let over = ui.hovered(out);
    ui.p.circle(
        out.center().0,
        out.center().1,
        side / 2.0,
        if focused {
            pal.primary
        } else {
            pal.on_surface.with_alpha(if over { 0.16 } else { 0.08 })
        },
    );
    ui.click(out, Action::Session(SessionAction::Logout));
    ui.p.icon(
        icons::LOGOUT,
        out.center().0,
        out.center().1,
        side * 0.55,
        0.0,
        if focused {
            pal.on_primary
        } else {
            pal.on_surface
        },
    );
    // Its name shows as the pointer asks what it is.
    if over || focused {
        let label = word("session_logout");
        let style = TextStyle::new(12.0 * u).weight(600.0);
        let (w, _) = ui.p.measure(label, style);
        let tip = Rect::new(
            out.x - w - 22.0 * u,
            r.y + r.h * 0.14,
            w + 16.0 * u,
            r.h * 0.72,
        );
        ui.p.rect(tip, tip.h / 2.0, pal.surface_container_highest);
        ui.p.text(
            label,
            Rect::new(tip.x + 8.0 * u, tip.y, w + 4.0, tip.h),
            style,
            pal.on_surface,
        );
    }
}

/// The network: its icon turns the radio on and off, the rest of the card
/// opens the networks around.
fn wifi(ui: &mut Ui, r: Rect, u: f32) {
    let pal = *ui.pal;
    let radius = ROUND * u * ui.config.appearance.rounding.scale;
    let report = ui.state.wifi.report.as_ref();
    let joined = report.and_then(|r| r.networks.iter().find(|n| n.connected));
    let adapter = report.is_none_or(|r| r.adapter);
    let network = ui.state.network;
    let ethernet = matches!(network, Some(Network::Ethernet));
    let radio = report.map_or(matches!(network, Some(Network::Wifi { .. })), |r| r.on);
    let (title, detail) = match (network, joined) {
        (Some(Network::Ethernet), _) => ("Ethernet".to_string(), word("wifi_connected")),
        (Some(Network::Wifi { has_internet, .. }), joined) => (
            joined.map_or_else(|| "Wi-Fi".to_string(), |n| n.ssid.clone()),
            if has_internet {
                word("wifi_connected")
            } else {
                word("cc_no_internet")
            },
        ),
        (_, Some(n)) => (n.ssid.clone(), word("wifi_connected")),
        _ if !adapter => ("Wi-Fi".to_string(), word("cc_unavailable")),
        _ if radio => ("Wi-Fi".to_string(), word("cc_not_connected")),
        _ => ("Wi-Fi".to_string(), word("cc_off")),
    };
    let scanning = ui.state.wifi.joining.is_some();
    card(ui, r, u, radius, None);
    ui.button(r, radius, pal.on_surface, Action::ToggleWifi);
    let side = 46.0 * u;
    let pad = 14.0 * u;
    let glyph = if scanning {
        icons::CACHED
    } else if radio && !ethernet && !matches!(network, Some(Network::Wifi { .. })) {
        icons::SIGNAL_WIFI_0_BAR
    } else {
        network_icon(network)
    };
    let (cx, cy) = (r.x + pad + side / 2.0, r.y + pad + side / 2.0);
    let on = radio || ethernet;
    if scanning {
        ui.p.circle(cx, cy, side / 2.0, pal.primary);
        let turn = spin(ui);
        ui.p.rotated(turn, cx, cy, |p| {
            p.icon(glyph, cx, cy, side * 0.56, 1.0, pal.on_primary);
        });
    } else if adapter {
        switch(ui, cx, cy, side, glyph, on, Action::WifiRadio(!radio));
    } else {
        switch(ui, cx, cy, side, glyph, on, Action::ToggleWifi);
    }
    more(ui, r, u);
    let w = r.w - pad * 2.0;
    ui.p.text(
        &title,
        Rect::new(r.x + pad, r.bottom() - 54.0 * u, w, 22.0 * u),
        TextStyle::new(15.0 * u).weight(700.0),
        pal.on_surface,
    );
    ui.p.text(
        detail,
        Rect::new(r.x + pad, r.bottom() - 32.0 * u, w, 18.0 * u),
        TextStyle::new(12.0 * u),
        pal.on_surface_variant,
    );
}

/// The small arrow in a card's corner: it opens into more.
fn more(ui: &mut Ui, r: Rect, u: f32) {
    let ink = ui.pal.on_surface_variant;
    ui.p.icon(
        icons::CHEVRON_RIGHT,
        r.right() - 20.0 * u,
        r.y + 22.0 * u,
        18.0 * u,
        0.0,
        ink,
    );
}

/// What plays: its cover, whose colour washes over the card, its names and
/// its controls.
fn playing(ui: &mut Ui, r: Rect, u: f32) {
    let pal = *ui.pal;
    let rounding = ui.config.appearance.rounding.scale;
    let radius = ROUND * u * rounding;
    let track = ui.state.media.clone();
    card(ui, r, u, radius, None);
    let pad = 14.0 * u;
    let side = 46.0 * u;
    let cover = Rect::new(r.x + pad, r.y + pad, side, side);
    let main = match &track {
        Some(_) => ui.state.cover_color.unwrap_or(pal.primary),
        None => pal.on_surface_variant,
    };
    if track.is_some() {
        ui.p.rect_vgradient(r, radius, main.with_alpha(0.42), main.with_alpha(0.1));
    }
    if track.is_some() {
        ui.button(r, radius, pal.on_surface, Action::OpenPlayer);
    }
    let art = track.as_ref().and_then(|t| t.artwork.clone());
    match (&track, art) {
        (Some(track), Some(art)) => {
            let key = image_key(&format!("cc:{}:{}", track.title, art.width));
            ui.p.glow(cover, 12.0 * u * rounding, main.with_alpha(0.5), 12.0 * u);
            ui.p.image(key, &art, cover, 12.0 * u * rounding);
        }
        _ => {
            ui.p.rect(cover, 12.0 * u * rounding, main.with_alpha(0.22));
            let (cx, cy) = cover.center();
            ui.p.icon(icons::MUSIC_NOTE, cx, cy, side * 0.5, 1.0, main);
        }
    }
    if let Some(track) = &track {
        let eq = Rect::new(
            r.right() - pad - 18.0 * u,
            r.y + pad + 2.0 * u,
            18.0 * u,
            16.0 * u,
        );
        equalizer(ui, eq, pal.on_surface, track.playing);
    }
    let w = r.w - pad * 2.0;
    let (title, artist) = track.as_ref().map_or_else(
        || (text().nothing_playing.to_string(), String::new()),
        |t| (t.title.clone(), t.artist.clone()),
    );
    ui.p.text(
        &title,
        Rect::new(r.x + pad, r.y + 63.0 * u, w, 19.0 * u),
        TextStyle::new(13.5 * u).weight(700.0),
        pal.on_surface,
    );
    ui.p.text(
        &artist,
        Rect::new(r.x + pad, r.y + 81.0 * u, w, 16.0 * u),
        TextStyle::new(11.5 * u),
        pal.on_surface_variant,
    );
    let Some(track) = track else {
        return;
    };
    let b = 32.0 * u;
    let cy = r.bottom() - 22.0 * u;
    let play = if track.playing {
        icons::PAUSE
    } else {
        icons::PLAY_ARROW
    };
    for (k, glyph, can, control) in [
        (
            -1.0,
            icons::SKIP_PREVIOUS,
            track.previous,
            Control::Previous,
        ),
        (0.0, play, track.toggle, Control::PlayPause),
        (1.0, icons::SKIP_NEXT, track.next, Control::Next),
    ] {
        let cx = r.center().0 + k * 44.0 * u;
        let at = Rect::new(cx - b / 2.0, cy - b / 2.0, b, b);
        if can {
            ui.button(at, b / 2.0, pal.on_surface, Action::Media(control));
        }
        let size = if k == 0.0 { 26.0 } else { 21.0 } * u;
        let ink = pal.on_surface.with_alpha(if can { 1.0 } else { 0.3 });
        ui.p.icon(glyph, cx, cy, size, 1.0, ink);
    }
}

/// Brightness and volume side by side, filled from the bottom; the volume
/// alone takes both places on a screen whose brightness cannot be set.
fn levels(ui: &mut Ui, r: Rect, u: f32, monitor: isize) {
    let (volume, muted) = ui
        .state
        .volume
        .map_or((0.0, true), |v| (f32::from(v.percent) / 100.0, v.muted));
    let max = ui.config.services.max_volume;
    let shown = (volume / max).clamp(0.0, 1.0);
    let glyph = volume_icon(volume, muted);
    let mut sound = r;
    if let Some(&light) = ui.state.brightness.get(&monitor) {
        let w = (r.w - GAP * u) / 2.0;
        sound = Rect::new(r.right() - w, r.y, w, r.h);
        let sun = if light < 0.34 {
            icons::BRIGHTNESS_LOW
        } else if light < 0.67 {
            icons::BRIGHTNESS_MEDIUM
        } else {
            icons::BRIGHTNESS_HIGH
        };
        let at = Rect::new(r.x, r.y, w, r.h);
        let slider = Slider::Brightness(monitor);
        let wheel = Action::BrightnessStep(monitor, 0);
        level(ui, at, u, light, sun, false, slider, wheel);
    }
    let wheel = Action::VolumeStep(0);
    level(ui, sound, u, shown, glyph, muted, Slider::Volume, wheel);
}

#[allow(clippy::too_many_arguments)]
fn level(
    ui: &mut Ui,
    r: Rect,
    u: f32,
    value: f32,
    glyph: char,
    dim: bool,
    slider: Slider,
    wheel: Action,
) {
    let pal = *ui.pal;
    let radius = ROUND * u * ui.config.appearance.rounding.scale;
    let value = value.clamp(0.0, 1.0);
    card(ui, r, u, radius, None);
    // Near-white on a dark theme, the accent on a light one.
    let (fill, on_fill) = if is_dark(ui) {
        (pal.on_surface.with_alpha(0.94), pal.surface.with_alpha(1.0))
    } else {
        (pal.primary, pal.on_primary)
    };
    let fill = if dim { fill.with_alpha(0.4) } else { fill };
    let top = r.bottom() - r.h * value;
    if value > 0.0 {
        ui.p.clip(Rect::new(r.x, top, r.w, r.bottom() - top));
        ui.p.rect(r, radius, fill);
        ui.p.unclip();
    }
    if ui.hovered(r) {
        ui.p.rect(r, radius, pal.on_surface.with_alpha(0.05));
    }
    let ink = |y: f32| if y > top { on_fill } else { pal.on_surface };
    let label = Rect::new(r.x, r.y + 12.0 * u, r.w, 20.0 * u);
    ui.p.text(
        &format!("{}%", (value * 100.0).round() as u32),
        label,
        TextStyle::new(13.0 * u).weight(700.0).center(),
        ink(label.center().1),
    );
    let cy = r.bottom() - 24.0 * u;
    ui.p.icon(glyph, r.center().0, cy, 24.0 * u, 1.0, ink(cy));
    ui.slider(r, slider);
    ui.scroll(r, wheel);
}

/// Capture, mute, Bluetooth and Settings.
fn tiles(ui: &mut Ui, r: Rect, u: f32) {
    let gap = GAP * u;
    let (w, h) = ((r.w - gap) / 2.0, (r.h - gap) / 2.0);
    let at = |col: f32, line: f32| Rect::new(r.x + col * (w + gap), r.y + line * (h + gap), w, h);
    let muted = ui.state.volume.is_some_and(|v| v.muted);
    tile(
        ui,
        at(0.0, 0.0),
        u,
        icons::SCREENSHOT_REGION,
        word("cc_capture"),
        false,
        Action::Screenshot,
    );
    tile(
        ui,
        at(1.0, 0.0),
        u,
        icons::VOLUME_OFF,
        word(if muted { "cc_unmute" } else { "cc_mute" }),
        muted,
        Action::ToggleMute,
    );
    let bluetooth = at(0.0, 1.0);
    match ui.state.bluetooth {
        Some(on) => {
            let glyph = if on {
                icons::BLUETOOTH
            } else {
                icons::BLUETOOTH_DISABLED
            };
            // Its icon turns it on and off, its name opens the devices.
            tile(
                ui,
                bluetooth,
                u,
                glyph,
                "Bluetooth",
                on,
                Action::ToggleBluetooth,
            );
            let side = 34.0 * u;
            let (cx, cy) = (bluetooth.center().0, bluetooth.y + h * 0.38);
            ui.click(
                Rect::new(cx - side / 2.0, cy - side / 2.0, side, side),
                Action::BluetoothRadio(!on),
            );
        }
        None => tile(
            ui,
            bluetooth,
            u,
            icons::BLUETOOTH_DISABLED,
            "Bluetooth",
            false,
            Action::ToggleBluetooth,
        ),
    }
    tile(
        ui,
        at(1.0, 1.0),
        u,
        icons::SETTINGS,
        word("cc_settings"),
        false,
        Action::OpenSettings,
    );
}

/// An icon over its name.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut Ui, r: Rect, u: f32, glyph: char, name: &str, lit: bool, action: Action) {
    let pal = *ui.pal;
    let radius = 20.0 * u * ui.config.appearance.rounding.scale;
    card(ui, r, u, radius, lit.then_some(pal.primary));
    let ink = if lit { pal.on_primary } else { pal.on_surface };
    ui.button(r, radius, ink, action);
    let cx = r.center().0;
    ui.p.icon(
        glyph,
        cx,
        r.y + r.h * 0.38,
        23.0 * u,
        if lit { 1.0 } else { 0.0 },
        ink,
    );
    ui.p.text(
        name,
        Rect::new(
            r.x + 3.0 * u,
            r.bottom() - r.h * 0.37,
            r.w - 6.0 * u,
            16.0 * u,
        ),
        TextStyle::new(11.0 * u).weight(600.0).center(),
        ink,
    );
}

/// `m:ss`, or `h:mm:ss` from an hour.
pub fn clock_text(left: Duration) -> String {
    // Rounded up, so it starts at the time asked for and ends at zero.
    let s = left.as_millis().div_ceil(1000) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// The timer: its minutes to choose, or what is left of it.
fn timer(ui: &mut Ui, r: Rect, u: f32) {
    let pal = *ui.pal;
    let pad = 14.0 * u;
    let radius = ROUND * u * ui.config.appearance.rounding.scale;
    card(ui, r, u, radius, None);
    let running = ui.state.timer;
    let left = running.map(|t| t.ends.saturating_duration_since(ui.now));
    let side = 38.0 * u;
    let (cx, cy) = (r.x + pad + side / 2.0, r.y + 11.0 * u + side / 2.0);
    ui.p.circle(cx, cy, side / 2.0, pal.tertiary);
    ui.p.icon(icons::TIMER, cx, cy, side * 0.58, 1.0, pal.on_tertiary);
    if let (Some(timer), Some(left)) = (running, left) {
        let part = left.as_secs_f32() / timer.total.as_secs_f32().max(1.0);
        ui.p.arc(
            cx,
            cy,
            side / 2.0 + 3.0 * u,
            0.0,
            std::f32::consts::TAU * part.clamp(0.0, 1.0),
            2.0 * u,
            pal.tertiary,
        );
    }
    let x = r.x + pad + side + 12.0 * u;
    let w = r.right() - pad - x;
    ui.p.text(
        word("timer_title"),
        Rect::new(x, r.y + 11.0 * u, w, 20.0 * u),
        TextStyle::new(14.0 * u).weight(700.0),
        pal.on_surface,
    );
    let detail = match running {
        Some(timer) => format!("{} min", timer.total.as_secs().div_ceil(60)),
        None => word("timer_pick").to_string(),
    };
    ui.p.text(
        &detail,
        Rect::new(x, r.y + 31.0 * u, w, 17.0 * u),
        TextStyle::new(11.5 * u),
        pal.on_surface_variant,
    );
    if let Some(left) = left {
        let left = clock_text(left);
        let style = TextStyle::new(25.0 * u).weight(700.0);
        let (lw, _) = ui.p.measure(&left, style);
        let at = Rect::new(x + w - lw - 2.0, r.y + 11.0 * u, lw + 4.0, side);
        ui.p.text(&left, at, style, pal.on_surface);
    }
    let gap = 7.0 * u;
    let h = 30.0 * u;
    let y = r.bottom() - 11.0 * u - h;
    let chips: Vec<(String, Action)> = if running.is_some() {
        vec![
            ("+1 min".into(), Action::TimerAdd(1)),
            ("+5 min".into(), Action::TimerAdd(5)),
            (word("timer_cancel").into(), Action::TimerStop),
        ]
    } else {
        MINUTES
            .iter()
            .map(|&m| (m.to_string(), Action::TimerStart(m)))
            .collect()
    };
    let n = chips.len() as f32;
    let cw = (r.w - pad * 2.0 - gap * (n - 1.0)) / n;
    for (k, (label, action)) in chips.into_iter().enumerate() {
        let chip = Rect::new(r.x + pad + k as f32 * (cw + gap), y, cw, h);
        let over = ui.hovered(chip);
        ui.p.rect(
            chip,
            h / 2.0,
            if over {
                pal.tertiary
            } else {
                pal.on_surface.with_alpha(0.1)
            },
        );
        ui.click(chip, action);
        ui.p.text(
            &label,
            chip,
            TextStyle::new(12.5 * u).weight(650.0).center(),
            if over {
                pal.on_tertiary
            } else {
                pal.on_surface
            },
        );
    }
}

/// Lock, sleep, restart and shut down.
fn ends(ui: &mut Ui, r: Rect, u: f32, session: &SessionState) {
    let pal = *ui.pal;
    let gap = GAP * u;
    let w = (r.w - gap * 3.0) / 4.0;
    for (k, (action, glyph)) in BUTTONS.iter().take(4).enumerate() {
        let at = Rect::new(r.x + k as f32 * (w + gap), r.y, w, r.h);
        let lit = session.focused == Some(k) || ui.hovered(at);
        let off = *action == SessionAction::Shutdown;
        // Shutting down warns in the error colour.
        let (ground, ink) = match (lit, off) {
            (true, true) => (Some(pal.error), pal.on_error),
            (true, false) => (Some(pal.primary), pal.on_primary),
            (false, true) => (None, pal.error),
            (false, false) => (None, pal.on_surface),
        };
        let radius = 20.0 * u * ui.config.appearance.rounding.scale;
        card(ui, at, u, radius, ground);
        ui.button(at, radius, ink, Action::Session(*action));
        ui.p.icon(
            *glyph,
            at.center().0,
            at.y + r.h * 0.37,
            22.0 * u,
            if lit { 1.0 } else { 0.0 },
            ink,
        );
        let name = word(match action {
            SessionAction::Lock => "session_lock",
            SessionAction::Sleep => "session_sleep",
            SessionAction::Shutdown => "session_shutdown",
            _ => "session_restart",
        });
        ui.p.text(
            name,
            Rect::new(
                at.x + 2.0 * u,
                at.bottom() - r.h * 0.38,
                w - 4.0 * u,
                16.0 * u,
            ),
            TextStyle::new(11.0 * u).weight(600.0).center(),
            ink,
        );
    }
}

/// The timer's end, over everything in a corner, until it is clicked or a
/// minute goes by.
pub fn timer_notice(ui: &mut Ui, area: Rect) {
    let Some((_, minutes)) = ui.state.timer_done else {
        return;
    };
    let t = *ui.t;
    let pal = *ui.pal;
    let text = format!("{} · {minutes} min", word("timer_done"));
    let style = TextStyle::new(t.font.normal).weight(650.0);
    let (text_w, _) = ui.p.measure(&text, style);
    let h = t.font.normal * 3.2;
    let w = h + text_w + h * 0.95;
    let margin = 18.0;
    // Above the charger's own notice, which comes in the same corner.
    let pill = Rect::new(
        area.right() - w - margin,
        area.bottom() - h * 2.1 - margin,
        w,
        h,
    );
    ui.p.glow(pill, h / 2.0, pal.tertiary.with_alpha(0.45), 16.0);
    // It comes over any window: even of glass, its ground hides their text.
    ui.p.lens(pill, h / 2.0);
    ui.p.rect(pill, h / 2.0, pal.surface.with_alpha(0.9));
    ui.p.outline(pill, h / 2.0, 1.0, pal.tertiary.with_alpha(0.5));
    let (cx, cy) = (pill.x + h / 2.0, pill.center().1);
    ui.p.circle(cx, cy, h * 0.34, pal.tertiary);
    ui.p.icon(icons::TIMER, cx, cy, h * 0.42, 1.0, pal.on_tertiary);
    ui.p.text(
        &text,
        Rect::new(pill.x + h * 0.98, pill.y, text_w + 4.0, h),
        style,
        pal.on_surface,
    );
    ui.button(pill, h / 2.0, pal.on_surface, Action::TimerDismiss);
    ui.p.icon(
        icons::CLOSE,
        pill.right() - h * 0.45,
        cy,
        h * 0.34,
        0.0,
        pal.on_surface_variant,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_is_on_nothing_until_an_arrow() {
        let mut state = SessionState::default();
        assert_eq!(state.focused, None);
        state.move_focus(1);
        assert_eq!(state.focused, Some(0));
        state.move_focus(-1);
        assert_eq!(state.focused, Some(BUTTONS.len() - 1));
        let mut back = SessionState::default();
        back.move_focus(-1);
        assert_eq!(back.focused, Some(BUTTONS.len() - 1));
    }

    #[test]
    fn the_timer_counts_from_what_was_asked_to_zero() {
        assert_eq!(clock_text(Duration::from_secs(300)), "5:00");
        assert_eq!(clock_text(Duration::from_millis(299_400)), "5:00");
        assert_eq!(clock_text(Duration::from_secs(59)), "0:59");
        assert_eq!(clock_text(Duration::from_secs(3600)), "1:00:00");
        assert_eq!(clock_text(Duration::ZERO), "0:00");
    }
}
