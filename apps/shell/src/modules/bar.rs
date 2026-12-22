//! The vertical bar on the left edge.
//!
//! Its look is Norbanner's own: two gradient orbs (the logo and power) close
//! the bar at each end; workspaces are numbered orbs, the current one glowing
//! in the wallpaper's colours, each with tiles for the apps on it; a record
//! disc for what is playing, with its progress ring; large gradient clock
//! digits; and a battery drawn as a capsule of liquid. Everything takes its
//! colours from the Material You scheme.

use std::time::Instant;

use norbanner_config::Config;
use norbanner_core::{
    anim::{Anim, Curve, logo_key},
    geom::Rect,
};
use norbanner_shell::status::Network;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    layout::{self, Item, Justify},
    render::paint::TextStyle,
    state::{DesktopApp, image_key},
    ui::Ui,
};

/// Per-screen bar state that outlives a frame.
pub struct BarState {
    /// Where the active app's selector sits, relative to the workspace
    /// island; it slides between tiles.
    selector: Anim,
    selector_shown: bool,
    /// The current workspace's app tiles last frame, for the windows panel.
    pub app_tiles: Vec<(Rect, DesktopApp)>,
    /// The tray button last frame, for the background apps bubble.
    pub tray: Option<Rect>,
    /// The network icon last frame, for the Wi-Fi panel.
    pub network: Option<Rect>,
    /// The Bluetooth icon last frame, for the Bluetooth panel.
    pub bluetooth: Option<Rect>,
    /// The keyboard language last frame, for its bubble.
    pub keyboard: Option<Rect>,
    /// The battery icon last frame, for the battery panel.
    pub battery: Option<Rect>,
    /// The power button (the user's picture) last frame, for the session
    /// bubble.
    pub power: Option<Rect>,
    /// The logo last frame, which an animated GIF redraws as it moves.
    pub logo: Option<Rect>,
    /// The app folders' tiles last frame (with each folder's place), and
    /// the + that makes one.
    pub folder_tiles: Vec<(Rect, usize)>,
    pub add_folder: Option<Rect>,
    /// The folder whose bubble is open (or closing), or [`MORE`].
    pub folder_open: Option<usize>,
    /// The apps there was no room for, each with its desktop: the [`MORE`]
    /// bubble shows them.
    pub hidden: Vec<(usize, DesktopApp)>,
}

/// The place, among the app folders', of the button that shows the apps the
/// bar has no room for.
pub const MORE: usize = usize::MAX;

/// Each desktop's apps as this bar shows them.
type Apps = [Vec<DesktopApp>];

impl Default for BarState {
    fn default() -> Self {
        Self {
            selector: Anim::new(0.0),
            selector_shown: false,
            app_tiles: Vec::new(),
            tray: None,
            network: None,
            bluetooth: None,
            keyboard: None,
            battery: None,
            power: None,
            logo: None,
            folder_tiles: Vec::new(),
            add_folder: None,
            folder_open: None,
            hidden: Vec::new(),
        }
    }
}

impl BarState {
    pub fn animating(&self, now: Instant) -> bool {
        self.selector.animating(now)
    }
}

/// The bar's full width for these tokens and border.
pub fn width(ui_inner: f32, border: f32, padding_small: f32) -> f32 {
    ui_inner + padding_small.max(border) * 2.0
}

/// The bar's full width on a screen Windows scales by `screen_scale`, at
/// the user's size for it.
pub fn width_for(config: &Config, screen_scale: f32) -> f32 {
    let t = crate::tokens::Tokens::for_bar(config, screen_scale);
    width(t.bar_inner, config.border.thickness, t.padding.small)
}

enum Entry {
    Logo,
    Workspaces,
    Spacer,
    ActiveWindow,
    Tray,
    Weather,
    ClaudeQuota,
    Clock,
    StatusIcons,
    Power,
    Music,
}

fn entry(id: &str) -> Option<Entry> {
    Some(match id {
        "logo" => Entry::Logo,
        "workspaces" => Entry::Workspaces,
        "spacer" => Entry::Spacer,
        "activeWindow" => Entry::ActiveWindow,
        "tray" => Entry::Tray,
        "weather" => Entry::Weather,
        "claudeQuota" => Entry::ClaudeQuota,
        "clock" => Entry::Clock,
        "statusIcons" => Entry::StatusIcons,
        "power" => Entry::Power,
        "music" => Entry::Music,
        _ => return None,
    })
}

/// What the bar leaves out when the screen is too short for everything.
/// The open apps go last: first the weekday and the tray button, then fewer
/// app tiles. Weather stays visible because it is a configured bar item.
#[derive(Clone, Copy, Debug)]
struct Fit {
    max_tiles: usize,
    no_tray: bool,
    no_weekday: bool,
}

impl Fit {
    /// From roomiest to tightest.
    fn levels(max_tiles: usize) -> Vec<Self> {
        let full = Self {
            max_tiles,
            no_tray: false,
            no_weekday: false,
        };
        let mut levels = vec![
            full,
            Self {
                no_weekday: true,
                ..full
            },
            Self {
                no_weekday: true,
                no_tray: true,
                ..full
            },
        ];
        let tightest = levels[levels.len() - 1];
        for tiles in (0..max_tiles).rev() {
            levels.push(Self {
                max_tiles: tiles,
                ..tightest
            });
        }
        levels
    }
}

/// The two accent colours every gradient runs between.
/// The bar's two accents, for its gradients: the main colour and the
/// tertiary, each as it is whenever it stands out on the bar. A tertiary that
/// does not (a dark grey on a black bar) gives way to a lighter main colour,
/// so a gradient never fades into the bar.
fn accents(ui: &Ui) -> (Color, Color) {
    let ground = ui.pal.surface;
    let a = ui.pal.primary.legible_large_on(ground);
    let b = if ui.pal.tertiary.stands_out_on(ground) {
        ui.pal.tertiary
    } else {
        a.towards_ink_of(ground, 0.4)
    };
    (a, b)
}

/// The bar's long axis: vertical on the left and right edges, horizontal on
/// the top and bottom ones.
use layout::Axis as Along;

pub fn draw(ui: &mut Ui, bar: Rect, state: &mut BarState, monitor: isize) {
    let t = *ui.t;
    let inner = t.bar_inner;
    let along = Along::of(bar);
    let (cross_start, cross_len) = along.cross(bar);
    let cross = cross_start + (cross_len - inner) / 2.0;
    let entries: Vec<Entry> = ui
        .config
        .bar
        .entries
        .iter()
        .filter(|e| e.enabled)
        .filter_map(|e| entry(&e.id))
        .collect();

    // Heights of fixed entries. The active window takes what its name
    // needs (up to what is left); spacers share the rest. Entries with
    // nothing to show take no room at all.
    let active_natural = {
        let style = TextStyle::new(t.font.normal).weight(600.0);
        let (w, _) = ui.p.measure(&active_label(ui), style);
        // A little slack: text laid out at exactly its width gets ellipsised.
        w + 6.0
    };
    let has_active = entries.iter().any(|e| matches!(e, Entry::ActiveWindow));
    let vertical = matches!(along, Along::Vertical);
    let weather_len = if entries.iter().any(|e| matches!(e, Entry::Weather)) {
        super::weather::chip_length(ui, vertical)
    } else {
        0.0
    };
    let quota = match &ui.state.claude_quota {
        Some(quota) if entries.iter().any(|e| matches!(e, Entry::ClaudeQuota)) => quota.bar_rows(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs() as i64),
        ),
        _ => Vec::new(),
    };
    let quota_widths: Vec<f32> = quota
        .iter()
        .map(|(name, percent, _)| {
            if vertical {
                0.0
            } else {
                ui.p.measure(&quota_label(name, percent), quota_style(&t)).0
            }
        })
        .collect();
    let quota_len = quota_length(&t, vertical, &quota_widths);
    let clock_len = if !vertical && entries.iter().any(|e| matches!(e, Entry::Clock)) {
        clock_length(ui)
    } else {
        0.0
    };
    let keyboard_w = if vertical { 0.0 } else { keyboard_width(ui) };
    let spacing = t.spacing.medium;
    let centered = ui.config.bar.centered;
    let v_padding = t.padding.large;
    let apps = ui.state.bar_apps(ui.config, monitor);
    let music_len = if entries.iter().any(|e| matches!(e, Entry::Music)) {
        music_length(ui, vertical)
    } else {
        0.0
    };
    let heights_for = |fit: Fit| -> Vec<Option<f32>> {
        entries
            .iter()
            .map(|e| match e {
                // Gathered in the middle: no room between the items.
                Entry::Spacer if centered => Some(0.0),
                Entry::Spacer | Entry::ActiveWindow => None,
                Entry::Music => Some(music_len),
                Entry::Logo => Some(inner),
                Entry::Workspaces => Some(workspaces_height(ui, &apps, fit)),
                Entry::Tray => Some(if fit.no_tray { 0.0 } else { inner * 0.6 }),
                Entry::Weather => Some(weather_len),
                Entry::ClaudeQuota => Some(quota_len),
                Entry::Clock => Some(if vertical {
                    clock_height(ui, fit)
                } else {
                    clock_len
                }),
                Entry::StatusIcons => Some(status_height(ui, along, keyboard_w)),
                Entry::Power => Some(inner),
            })
            .collect()
    };
    // The app's name at an end of the bar with a spacer beside it (the
    // icons and the name swapped): the name takes that spacer's room and
    // sits in the middle of the gap, not against the edge.
    let last = entries.len().saturating_sub(1);
    let absorbed = if centered || entries.len() < 2 {
        None
    } else if matches!(entries[0], Entry::ActiveWindow) && matches!(entries[1], Entry::Spacer) {
        Some(1)
    } else if matches!(entries[last], Entry::ActiveWindow)
        && matches!(entries[last - 1], Entry::Spacer)
    {
        Some(last - 1)
    } else {
        None
    };
    // Each entry as a flex item: a fixed length, or a share of the rest.
    let items_for = |heights: &[Option<f32>], active_h: f32| -> Vec<Item> {
        entries
            .iter()
            .zip(heights)
            .enumerate()
            .map(|(n, (entry, height))| match (entry, height) {
                _ if absorbed == Some(n) => Item::fixed(0.0),
                (_, Some(h)) => Item::fixed(*h),
                (Entry::ActiveWindow, None) if absorbed.is_some() => Item::grow(1.0),
                (Entry::ActiveWindow, None) => Item::fixed(active_h),
                _ => Item::grow(1.0),
            })
            .collect()
    };
    let fixed_for = |heights: &[Option<f32>]| layout::needed(&items_for(heights, 0.0), spacing);
    // The app's name counts when choosing what to leave out (up to a
    // reasonable length), so it is not the first thing squeezed.
    let wanted_name = if has_active {
        active_natural.min(t.bar_inner * 4.0) + spacing
    } else {
        0.0
    };
    // The roomiest layout that fits.
    let available = along.span(bar).1 - v_padding * 2.0;
    let levels = Fit::levels(ui.config.bar.workspaces.max_window_icons as usize);
    let (fit, heights) = levels
        .iter()
        .map(|&fit| (fit, heights_for(fit)))
        .find(|(_, heights)| fixed_for(heights) + wanted_name <= available)
        .unwrap_or_else(|| {
            let fit = levels[levels.len() - 1];
            (fit, heights_for(fit))
        });
    let fixed = fixed_for(&heights);
    let left = (available - fixed).max(0.0);
    let active_h = if has_active {
        active_natural.min(left)
    } else {
        0.0
    };
    let items = items_for(&heights, active_h);
    let slots = layout::flex(
        &items,
        along.span(bar).0 + v_padding,
        available,
        spacing,
        if centered {
            Justify::Center
        } else {
            Justify::Start
        },
    );

    // Scrolling: workspaces over the workspace island, volume over the
    // first half, brightness over the second.
    let (first_half, second_half) = match along {
        Along::Vertical => (
            Rect::new(bar.x, bar.y, bar.w, bar.h / 2.0),
            Rect::new(bar.x, bar.y + bar.h / 2.0, bar.w, bar.h / 2.0),
        ),
        Along::Horizontal => (
            Rect::new(bar.x, bar.y, bar.w / 2.0, bar.h),
            Rect::new(bar.x + bar.w / 2.0, bar.y, bar.w / 2.0, bar.h),
        ),
    };
    if ui.config.bar.scroll_actions.volume {
        ui.scroll(first_half, Action::VolumeStep(0));
    }
    if ui.config.bar.scroll_actions.brightness {
        ui.scroll(second_half, Action::BrightnessStep(monitor, 0));
    }

    state.app_tiles.clear();
    state.folder_tiles.clear();
    state.hidden.clear();
    state.add_folder = None;
    state.tray = None;
    state.network = None;
    state.bluetooth = None;
    state.keyboard = None;
    state.battery = None;
    state.power = None;
    state.logo = None;
    // The items sit in the frame itself, whole or gathered in the middle:
    // the bar is one with it, with no pane, edge or island of its own.
    for (entry, slot) in entries.iter().zip(&slots) {
        let Some(slot) = *slot else { continue };
        let rect = along.rect(slot, (cross, inner));
        match entry {
            Entry::Logo => {
                state.logo = Some(rect);
                logo(ui, rect);
            }
            Entry::Workspaces => {
                workspaces(ui, rect, state, &apps, fit, along, monitor);
            }
            Entry::Spacer => {}
            Entry::ActiveWindow => active_window(ui, rect, along),
            Entry::Tray => {
                state.tray = Some(rect);
                tray(ui, rect);
            }
            Entry::Weather => super::weather::chip(ui, rect, vertical),
            Entry::ClaudeQuota => claude_quota(ui, rect, &quota, &quota_widths, along),
            Entry::Clock => clock(ui, rect, fit, along),
            Entry::StatusIcons => status_icons(ui, rect, state, along, keyboard_w),
            Entry::Power => {
                state.power = Some(rect);
                power_button(ui, rect);
            }
            Entry::Music => music(ui, rect, along),
        }
    }
}

/// The corners of the apps' group: squarer than a pill, so the tiles inside
/// read as tiles.
fn group_radius(t: &crate::tokens::Tokens, rect: Rect) -> f32 {
    t.rounding.medium.min(rect.w / 2.0)
}

/// How long the music item is: its cover, words and button along a top or
/// bottom bar; nothing on a side bar or while nothing plays.
fn music_length(ui: &Ui, vertical: bool) -> f32 {
    // Only on a top or bottom bar: a side bar has no room for it.
    if vertical || ui.state.media.is_none() {
        return 0.0;
    }
    // Room for previous, play/pause and next too.
    ui.t.bar_inner * 7.6
}

/// Three little bars dancing to what plays: the sound when it is analysed,
/// otherwise a gentle dance; still while paused.
pub fn equalizer(ui: &mut Ui, eq: Rect, main: Color, playing: bool) {
    const BARS: usize = 3;
    let sound = ui.state.spectrum;
    let clock = ui
        .now
        .duration_since(*EQ_START.get_or_init(Instant::now))
        .as_secs_f32();
    for k in 0..BARS {
        let v = if !playing {
            0.2
        } else if sound.level > 0.01 {
            sound.bands[[3, 14, 30][k]].clamp(0.15, 1.0)
        } else {
            0.35 + 0.3 * (clock * (5.0 + k as f32 * 1.7) + k as f32).sin().abs()
        };
        let bw = eq.w / (BARS as f32 * 1.6);
        let h = eq.h * v;
        let x = eq.x + k as f32 * bw * 1.6;
        ui.p.rect(Rect::new(x, eq.bottom() - h, bw, h), bw / 2.0, main);
    }
}

/// The song playing: its cover (with a little equalizer while it plays),
/// title and artist, play/pause, and its progress as a thin line. A click
/// on it brings the player forward.
fn music(ui: &mut Ui, rect: Rect, along: Along) {
    let Some(track) = ui.state.media.clone() else {
        return;
    };
    let t = *ui.t;
    let pal = *ui.pal;
    let now = ui.now;
    let main = ui.state.cover_color.unwrap_or(pal.primary);
    let progress = track
        .timeline
        .map(|line| line.position_at(now).as_secs_f32() / line.duration.as_secs_f32().max(1.0));
    let side = rect.w.min(rect.h);
    let cover = Rect::new(rect.x, rect.y + (rect.h - side) / 2.0, side, side);
    let radius = side * 0.28;
    let hovered = ui.hovered(rect);
    let art_key = image_key(&format!(
        "barcover:{}:{}",
        track.title,
        track.artwork.as_ref().map_or(0, |a| a.width)
    ));
    let draw_cover = |ui: &mut Ui, r: Rect| match track.artwork.clone() {
        Some(art) => ui.p.image(art_key, &art, r, radius),
        None => {
            ui.p.rect(r, radius, main.with_alpha(0.85));
            ui.p.icon(
                icons::MUSIC_NOTE,
                r.center().0,
                r.center().1,
                r.w * 0.5,
                1.0,
                pal.on_primary,
            );
        }
    };
    if matches!(along, Along::Vertical) {
        return;
    }
    // A soft glass pill under it all; it lights up under the pointer.
    let lit = if hovered { 0.12 } else { 0.06 };
    ui.p.rect(rect, rect.h / 2.0, pal.on_surface.with_alpha(lit));
    let art = cover.inset(side * 0.12);
    draw_cover(ui, art);
    // The equalizer beside the cover: the sound when it is analysed,
    // otherwise a gentle dance; still while paused.
    let eq_w = side * 0.32;
    let eq = Rect::new(
        art.right() + side * 0.18,
        rect.y + side * 0.3,
        eq_w,
        side * 0.4,
    );
    equalizer(ui, eq, main, track.playing);
    // The words, then previous, play/pause and next.
    let small = side * 0.78;
    let next = Rect::new(
        rect.right() - small - side * 0.12,
        rect.y + (side - small) / 2.0,
        small,
        small,
    );
    let button = Rect::new(next.x - side, rect.y, side, side);
    let previous = Rect::new(button.x - small, next.y, small, small);
    let text_x = eq.right() + side * 0.22;
    let text_w = (previous.x - text_x - 4.0).max(0.0);
    let two_lines = rect.h >= 30.0;
    if two_lines {
        let line = rect.h * 0.36;
        ui.p.text(
            &track.title,
            Rect::new(text_x, rect.y + rect.h * 0.13, text_w, line),
            TextStyle::new(t.font.small).weight(650.0),
            pal.on_surface,
        );
        ui.p.text(
            &track.artist,
            Rect::new(text_x, rect.y + rect.h * 0.13 + line, text_w, line),
            TextStyle::new(t.font.small * 0.92),
            pal.on_surface_variant,
        );
    } else {
        ui.p.text(
            &format!("{} · {}", track.title, track.artist),
            Rect::new(text_x, rect.y, text_w, rect.h),
            TextStyle::new(t.font.small).weight(600.0),
            pal.on_surface,
        );
    }
    ui.click(
        Rect::new(rect.x, rect.y, previous.x - rect.x, rect.h),
        Action::OpenPlayer,
    );
    // Skipping back and forward, dimmed when the player can't.
    for (r, glyph, can, control) in [
        (
            previous,
            icons::SKIP_PREVIOUS,
            track.previous,
            crate::media::Control::Previous,
        ),
        (
            next,
            icons::SKIP_NEXT,
            track.next,
            crate::media::Control::Next,
        ),
    ] {
        if can && ui.hovered(r) {
            ui.p.circle(
                r.center().0,
                r.center().1,
                r.w * 0.42,
                pal.on_surface.with_alpha(0.1),
            );
        }
        ui.p.icon(
            glyph,
            r.center().0,
            r.center().1,
            r.w * 0.55,
            1.0,
            pal.on_surface.with_alpha(if can { 0.9 } else { 0.3 }),
        );
        if can {
            ui.click(r, Action::Media(control));
        }
    }
    let button_hovered = ui.hovered(button);
    if button_hovered {
        ui.p.circle(
            button.center().0,
            button.center().1,
            side * 0.38,
            pal.on_surface.with_alpha(0.1),
        );
    }
    ui.p.icon(
        if track.playing {
            icons::PAUSE
        } else {
            icons::PLAY_ARROW
        },
        button.center().0,
        button.center().1,
        side * 0.55,
        1.0,
        pal.on_surface,
    );
    if track.toggle {
        ui.click(button, Action::Media(crate::media::Control::PlayPause));
    }
    // The progress, a thin line along the bottom of the pill.
    if let Some(progress) = progress {
        let inset = rect.h / 2.0;
        let y = rect.bottom() - 2.5;
        let w = rect.w - inset * 2.0;
        ui.p.rect(
            Rect::new(rect.x + inset, y, w, 1.5),
            0.75,
            pal.on_surface.with_alpha(0.12),
        );
        ui.p.rect(
            Rect::new(rect.x + inset, y, w * progress.clamp(0.0, 1.0), 1.5),
            0.75,
            main,
        );
    }
}

static EQ_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

const QUOTA_LINE: f32 = 3.0;
const QUOTA_SLACK: f32 = 8.0;

fn quota_style(t: &crate::tokens::Tokens) -> TextStyle {
    TextStyle::new(t.font.small * 0.85).weight(700.0).center()
}

fn quota_text_line(t: &crate::tokens::Tokens) -> f32 {
    t.font.small * 1.3
}

fn quota_label(name: &str, percent: &str) -> String {
    format!("{name} {percent}")
}

fn quota_items(t: &crate::tokens::Tokens, vertical: bool, widths: &[f32]) -> Vec<Item> {
    let stacked = quota_text_line(t) * 2.0 + QUOTA_LINE;
    std::iter::once(t.icon.small)
        .chain(
            widths
                .iter()
                .map(|&w| if vertical { stacked } else { w + QUOTA_SLACK }),
        )
        .map(Item::fixed)
        .collect()
}

fn quota_length(t: &crate::tokens::Tokens, vertical: bool, widths: &[f32]) -> f32 {
    if widths.is_empty() {
        return 0.0;
    }
    layout::needed(&quota_items(t, vertical, widths), t.spacing.small) + t.padding.small * 2.0
}

/// Claude Code's plan quota: its icon, then each window's name and percent
/// (`7d 27%` along a top or bottom bar, stacked on a side bar) over a thin
/// line filled as far as the window is used.
fn claude_quota(
    ui: &mut Ui,
    rect: Rect,
    quota: &[(&str, String, f32)],
    widths: &[f32],
    along: Along,
) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, _) = accents(ui);
    let vertical = along == Along::Vertical;
    let style = quota_style(&t);
    let line = quota_text_line(&t);
    let (start, length) = along.span(rect);
    let slots = layout::flex(
        &quota_items(&t, vertical, widths),
        start + t.padding.small,
        length - t.padding.small * 2.0,
        t.spacing.small,
        Justify::Start,
    );
    let mut cells = slots
        .into_iter()
        .flatten()
        .map(|slot| along.rect(slot, along.cross(rect)));
    if let Some(icon) = cells.next() {
        let (cx, cy) = icon.center();
        ui.p.icon(icons::TERMINAL, cx, cy, t.icon.small, 1.0, a);
    }
    for (cell, (name, percent, used)) in cells.zip(quota) {
        let words = if vertical {
            vec![
                (name.to_string(), pal.on_surface_variant),
                (percent.clone(), pal.on_surface),
            ]
        } else {
            vec![(quota_label(name, percent), pal.on_surface)]
        };
        let below = line * words.len() as f32;
        let top = cell.center().1 - (below + QUOTA_LINE) / 2.0;
        for (n, (text, colour)) in words.iter().enumerate() {
            let at = Rect::new(cell.x, top + line * n as f32, cell.w, line);
            ui.p.text(text, at, style, *colour);
        }
        let w = if vertical {
            cell.w * 0.6
        } else {
            cell.w - QUOTA_SLACK
        };
        let track = Rect::new(cell.center().0 - w / 2.0, top + below, w, QUOTA_LINE);
        ui.p.rect(track, QUOTA_LINE / 2.0, pal.on_surface.with_alpha(0.12));
        ui.p.rect(
            Rect::new(track.x, track.y, w * used, QUOTA_LINE),
            QUOTA_LINE / 2.0,
            pal.primary,
        );
    }
}

/// The logo, on its own (no background): the image set in `bar.logo`, or
/// Norbanner's. It grows a little under the pointer. Click: the launcher.
fn logo(ui: &mut Ui, rect: Rect) {
    let hovered = ui.hovered(rect);
    ui.click(rect, Action::ToggleLauncher);
    let side = rect.w.min(rect.h) * if hovered { 0.92 } else { 0.82 };
    let image = rect.centered(side, side);
    if let Some((n, logo)) = ui.state.logo.clone() {
        let (i, _) = logo.frame(ui.now);
        if let Some(frame) = logo.frames.get(i) {
            ui.p.image_fit(image_key(&logo_key(n, i)), frame, image);
        }
    } else {
        let (cx, cy) = rect.center();
        let colour = ui.pal.primary;
        ui.p.icon(icons::DEPLOYED_CODE, cx, cy, side * 0.8, 1.0, colour);
    }
}

/// The workspaces holding windows, in order. A new one appears as soon as
/// something opens on it.
fn visible_desktops(apps: &Apps) -> Vec<usize> {
    apps.iter()
        .enumerate()
        .filter(|(_, apps)| !apps.is_empty())
        .map(|(i, _)| i)
        .collect()
}

fn apps_shown(ui: &Ui, apps: &Apps, index: usize, fit: Fit) -> usize {
    if !ui.config.bar.workspaces.show_windows {
        return 0;
    }
    apps.get(index)
        .map_or(0, |apps| apps.len().min(fit.max_tiles))
}

/// The apps that do not fit, each with its desktop.
fn apps_hidden(ui: &Ui, apps: &Apps, fit: Fit) -> Vec<(usize, DesktopApp)> {
    if !ui.config.bar.workspaces.show_windows {
        return Vec::new();
    }
    let rest = |(i, list): (usize, &Vec<DesktopApp>)| {
        let rest = list.iter().skip(fit.max_tiles);
        rest.map(|app| (i, app.clone())).collect::<Vec<_>>()
    };
    apps.iter().enumerate().flat_map(rest).collect()
}

fn item_height(ui: &Ui, apps: &Apps, index: usize, fit: Fit) -> f32 {
    let shown = apps_shown(ui, apps, index, fit) as f32;
    (shown * (ui.t.bar_tile + 2.0) - 2.0).max(0.0)
}

fn workspaces_height(ui: &Ui, apps: &Apps, fit: Fit) -> f32 {
    let t = ui.t;
    let groups: Vec<f32> = visible_desktops(apps)
        .iter()
        .map(|&i| item_height(ui, apps, i, fit))
        .filter(|&h| h > 0.0)
        .collect();
    // The app folders and the + after the apps, and the button for those
    // that do not fit.
    let more =
        apps.iter().any(|list| list.len() > fit.max_tiles) && ui.config.bar.workspaces.show_windows;
    let folders = folders_length(ui, more);
    if groups.is_empty() {
        return folders + t.padding.small * 2.0;
    }
    groups.iter().sum::<f32>()
        + group_gap(t) * groups.len() as f32
        + folders
        + t.padding.small * 2.0
}

/// The length the app folders, the + and (with `more`) the button of the
/// hidden apps take along the bar.
fn folders_length(ui: &Ui, more: bool) -> f32 {
    let n = ui.config.bar.folders.len() + 1 + usize::from(more);
    n as f32 * (ui.t.bar_tile + 2.0) - 2.0
}

/// Space between two workspaces' apps, with a divider in it.
fn group_gap(t: &crate::tokens::Tokens) -> f32 {
    t.spacing.medium
}

fn workspaces(
    ui: &mut Ui,
    rect: Rect,
    state: &mut BarState,
    apps: &Apps,
    fit: Fit,
    along: Along,
    monitor: isize,
) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let scale = ui.config.appearance.anim();
    // Squarer than a pill, so the tiles inside read as tiles.
    ui.p.rect(rect, group_radius(&t, rect), ui.layer);
    if ui.config.bar.scroll_actions.workspaces {
        ui.scroll(rect, Action::StepDesktop(0));
    }
    let current = ui.state.desktops.current;
    let front = ui.state.active.as_ref().map(|w| w.hwnd);
    let side = t.bar_tile;
    let (cx, cy) = rect.center();
    let start = along.span(rect).0;

    // Lay out each workspace's apps, a divider between workspaces.
    let mut tiles: Vec<(usize, Rect, DesktopApp)> = Vec::new();
    let mut pos = start + t.padding.small;
    let mut first = true;
    for i in visible_desktops(apps) {
        let shown = apps_shown(ui, apps, i, fit);
        if shown == 0 {
            continue;
        }
        if !first {
            let gap = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + gap / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + gap / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            ui.p.rect(divider, 0.75, pal.outline_variant);
            pos += gap;
        }
        first = false;
        for app in apps[i].iter().take(shown).cloned() {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            tiles.push((i, tile, app));
            pos += side + 2.0;
        }
        pos -= 2.0;
    }
    state.hidden = apps_hidden(ui, apps, fit);
    let more = (!state.hidden.is_empty()).then_some(MORE);
    // The app folders and the +, after a divider, then the hidden apps'.
    let mut folder_tiles: Vec<(usize, Rect)> = Vec::new();
    {
        if !first {
            let gap = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + gap / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + gap / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            ui.p.rect(divider, 0.75, pal.outline_variant);
            pos += gap;
        }
        for k in (0..=ui.config.bar.folders.len()).chain(more) {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            folder_tiles.push((k, tile));
            pos += side + 2.0;
        }
    }

    // The selector slides to the app in front: a soft tinted square with a
    // short accent bar on the island's edge.
    let target = tiles
        .iter()
        .find(|(_, _, app)| front.is_some_and(|hwnd| app.windows.contains(&hwnd)))
        .map(|(_, tile, _)| *tile)
        .or_else(|| {
            // It is one of those with no room: their button.
            let hidden = |hwnd| state.hidden.iter().any(|(_, a)| a.windows.contains(&hwnd));
            let more = folder_tiles.last().filter(|(k, _)| *k == MORE)?;
            front.is_some_and(hidden).then_some(more.1)
        })
        .map(|tile| match along {
            Along::Vertical => tile.y - rect.y,
            Along::Horizontal => tile.x - rect.x,
        });
    match target {
        Some(at) if !state.selector_shown => {
            state.selector.snap(at);
            state.selector_shown = true;
        }
        Some(at) => state
            .selector
            .set(at, Curve::ExpressiveFastSpatial, scale, ui.now),
        None => state.selector_shown = false,
    }
    if state.selector_shown {
        let at = start + state.selector.value(ui.now);
        let square = match along {
            Along::Vertical => Rect::new(cx - side / 2.0, at, side, side),
            Along::Horizontal => Rect::new(at, cy - side / 2.0, side, side),
        };
        ui.p.rect(square, side * 0.24, a.with_alpha(0.22));
        let accent = match along {
            Along::Vertical => Rect::new(rect.x + 1.5, at + side * 0.25, 3.0, side * 0.5),
            Along::Horizontal => Rect::new(at + side * 0.25, rect.y + 1.5, side * 0.5, 3.0),
        };
        ui.p.rect_gradient(accent, 1.5, a, b);
    }

    // The numbers show on the bar whose apps the keys open.
    let numbers = ui.state.app_numbers && ui.state.numbers_on.is_none_or(|shown| shown == monitor);
    let mut number = 0;
    for (i, tile, app) in tiles {
        let here = i == current;
        let is_front = front.is_some_and(|hwnd| app.windows.contains(&hwnd));
        if here {
            state.app_tiles.push((tile, app.clone()));
        }
        // A pinned app with no window opens it.
        let action = app.action(i);
        let open = !app.windows.is_empty();
        // An open app stands on a tile of its own; a pinned one does not.
        if open && !is_front && here {
            ui.p.rect(tile, side * 0.24, pal.on_surface.with_alpha(0.07));
        }
        let hovered = ui.button(tile, side * 0.24, pal.on_surface, action);
        let icon = tile.inset(side * if hovered { 0.06 } else { 0.1 });
        // Pinned apps that are not open are dimmed a little, and those on
        // other workspaces more.
        let opacity = match (open, here) {
            _ if hovered => 1.0,
            (true, true) => 1.0,
            (false, _) => 0.65,
            (true, false) => 0.5,
        };
        if let Some(image) = ui.state.icons.get(&app.app_id) {
            ui.p.faded(opacity, |p| {
                p.image_fit(image_key(&app.app_id), &image, icon);
            });
        } else {
            let (tx, ty) = tile.center();
            ui.p.circle(tx, ty, side / 6.0, pal.outline);
        }
        // Open, not in front: a dot where the one in front has its line.
        if open && !is_front {
            let dot = match along {
                Along::Vertical => Rect::new(rect.x + 1.5, tile.center().1 - 2.5, 3.0, 5.0),
                Along::Horizontal => Rect::new(tile.center().0 - 2.5, rect.y + 1.5, 5.0, 3.0),
            };
            ui.p.rect(dot, 1.5, pal.on_surface_variant.with_alpha(opacity * 0.8));
        }
        // How many windows it has, unless the numbers of the keys show.
        if app.windows.len() > 1 && !numbers {
            let before = ui.p.opacity;
            ui.p.opacity = before * if here { 1.0 } else { 0.6 };
            windows_badge(ui, tile, app.windows.len());
            ui.p.opacity = before;
        }
        // The Windows key is held: the number that opens it.
        if here {
            number += 1;
            if numbers && number <= 9 {
                let ink = (pal.inverse_surface, pal.inverse_on_surface);
                corner_badge(ui.p, tile, Corner::Top, &number.to_string(), ink);
            }
        }
    }
    folders(ui, state, &folder_tiles, side, a, along);
}

/// What the badge of an app with `windows` windows says.
fn count_label(windows: usize) -> String {
    if windows > 9 {
        "9+".into()
    } else {
        windows.to_string()
    }
}

/// How many windows an app has, on its tile's lower corner.
pub(super) fn windows_badge(ui: &mut Ui, tile: Rect, windows: usize) {
    let ink = (ui.pal.primary, ui.pal.on_primary);
    corner_badge(ui.p, tile, Corner::Bottom, &count_label(windows), ink);
}

/// Which of a tile's right corners a badge sits on.
#[derive(Clone, Copy)]
enum Corner {
    Top,
    Bottom,
}

/// A small pill with a number on a corner of `tile`.
fn corner_badge(
    p: &mut crate::render::Painter,
    tile: Rect,
    corner: Corner,
    text: &str,
    (fill, ink): (Color, Color),
) {
    let h = (tile.h * 0.42).max(11.0);
    let style = TextStyle::new(h * 0.76).weight(700.0).center();
    let w = (p.measure(text, style).0 + h * 0.5).max(h);
    let y = match corner {
        Corner::Top => tile.y - 1.0,
        Corner::Bottom => tile.bottom() - h + 1.0,
    };
    let badge = Rect::new(tile.right() - w + 2.0, y, w, h);
    // A thin shade all around sets it off whatever icon is under it.
    p.rect(
        badge.inset(-1.25),
        h / 2.0 + 1.25,
        crate::modules::clocks::black(0.3),
    );
    p.rect(badge, h / 2.0, fill);
    p.text(text, badge, style, ink);
}

/// The button of the apps there is no room for: an arrow to where their
/// bubble comes out, and how many they are.
fn more_button(ui: &mut Ui, tile: Rect, side: f32, hidden: usize, along: Along) {
    let pal = *ui.pal;
    ui.button(tile, side * 0.24, pal.on_surface, Action::OpenFolder(MORE));
    ui.p.rect(
        tile.inset(side * 0.1),
        side * 0.22,
        pal.surface_container_highest.fade(0.85),
    );
    // Down is the arrow up turned: the font has only that one.
    let (glyph, turn) = match (along, ui.config.bar.side) {
        (Along::Vertical, norbanner_config::Side::Right) => (icons::CHEVRON_LEFT, false),
        (Along::Vertical, _) => (icons::CHEVRON_RIGHT, false),
        (Along::Horizontal, side) => (
            icons::EXPAND_LESS,
            matches!(side, norbanner_config::Side::Top),
        ),
    };
    let (x, y) = tile.center();
    let size = side * 0.62;
    ui.p.rotated(if turn { 180.0 } else { 0.0 }, x, y, |p| {
        p.icon(glyph, x, y, size, 0.0, pal.on_surface);
    });
    windows_badge(ui, tile, hidden);
}

/// The app folders' tiles (up to four of their apps' icons in a square)
/// and the + that makes one.
fn folders(
    ui: &mut Ui,
    state: &mut BarState,
    tiles: &[(usize, Rect)],
    side: f32,
    a: Color,
    along: Along,
) {
    let pal = *ui.pal;
    let count = ui.config.bar.folders.len();
    for &(k, tile) in tiles {
        if k == count {
            state.add_folder = Some(tile);
            ui.button(tile, side * 0.24, pal.on_surface, Action::NewFolder);
            let (x, y) = tile.center();
            ui.p.outline(
                tile.inset(side * 0.14),
                side * 0.2,
                1.2,
                pal.outline.with_alpha(0.6),
            );
            ui.p.icon(
                crate::icons::ADD,
                x,
                y,
                side * 0.5,
                0.0,
                pal.on_surface_variant,
            );
            continue;
        }
        state.folder_tiles.push((tile, k));
        if k == MORE {
            more_button(ui, tile, side, state.hidden.len(), along);
            continue;
        }
        let open = state.folder_open == Some(k) && ui.hovered(tile);
        ui.button(tile, side * 0.24, pal.on_surface, Action::OpenFolder(k));
        let square = tile.inset(side * 0.1);
        ui.p.rect(
            square,
            side * 0.22,
            if open {
                a.with_alpha(0.24)
            } else {
                pal.surface_container_highest.fade(0.85)
            },
        );
        let apps: Vec<String> = ui.config.bar.folders[k]
            .apps
            .iter()
            .take(4)
            .cloned()
            .collect();
        // A little gallery: four places in a square, filled with the first
        // apps' icons.
        let inner = square.inset(side * 0.1);
        let mini = inner.w / 2.0 - 1.0;
        for n in 0..4 {
            let (col, row) = ((n % 2) as f32, (n / 2) as f32);
            let at = Rect::new(
                inner.x + col * (mini + 2.0),
                inner.y + row * (mini + 2.0),
                mini,
                mini,
            );
            let Some(id) = apps.get(n) else {
                // Still empty. A group with no apps at all shows its four
                // places in the accent colour, so it reads as a gallery.
                let (colour, alpha) = if apps.is_empty() {
                    (a, 0.75)
                } else {
                    (pal.on_surface, 0.1)
                };
                ui.p.rect(at.inset(1.0), mini * 0.28, colour.with_alpha(alpha));
                continue;
            };
            if let Some(image) = ui.state.icons.get(id) {
                ui.p.image_fit(image_key(id), &image, at);
            } else {
                let (x, y) = at.center();
                ui.p.circle(x, y, mini / 3.0, pal.outline);
            }
        }
    }
}

/// The active app's name ("Antigravity IDE"), not its window title. Until
/// the name is known, the part of the title after the last " - ", which is
/// where most apps put their own name.
fn app_label(ui: &Ui, active: &crate::state::ActiveWindow) -> String {
    ui.state.icons.name(&active.app_id).unwrap_or_else(|| {
        active
            .title
            .rsplit(" - ")
            .next()
            .unwrap_or(&active.title)
            .trim()
            .to_string()
    })
}

/// What the active-window entry reads: the active app's name, or the
/// project's name on the bare desktop, so the bar is never left empty there.
fn active_label(ui: &Ui) -> String {
    ui.state
        .active
        .as_ref()
        .map_or_else(|| DESKTOP_LABEL.to_string(), |active| app_label(ui, active))
}

const DESKTOP_LABEL: &str = "Norbanner";

fn active_window(ui: &mut Ui, rect: Rect, along: Along) {
    let active = ui.state.active.clone();
    let t = *ui.t;
    // Just the app's name, reading along the bar in the main colour: plain,
    // so every letter reads (a gradient faded its end into the bar).
    let (a, _) = accents(ui);
    let label = active_label(ui);
    let style = TextStyle::new(t.font.normal).weight(600.0);
    let (text_w, _) = ui.p.measure(&label, style);
    let shown = (text_w + 6.0).min(along.span(rect).1);
    if shown < 20.0 {
        return;
    }
    let line = t.font.normal * 1.5;
    match along {
        Along::Vertical => {
            let (cx, _) = rect.center();
            if let Some(active) = active {
                ui.click(
                    Rect::new(rect.x, rect.center().1 - shown / 2.0, rect.w, shown),
                    Action::FocusWindow(active.hwnd),
                );
            }
            // In the middle of its room (which is the name's own length,
            // or a whole gap at an end of the bar).
            let cy = rect.center().1;
            let text_rect = Rect::new(cx - shown / 2.0, cy - line / 2.0, shown, line);
            ui.p.rotated(90.0, cx, cy, |p| {
                p.text(&label, text_rect, style, a);
            });
        }
        Along::Horizontal => {
            let (_, cy) = rect.center();
            if let Some(active) = active {
                ui.click(
                    Rect::new(rect.center().0 - shown / 2.0, rect.y, shown, rect.h),
                    Action::FocusWindow(active.hwnd),
                );
            }
            let cx = rect.center().0;
            let text_rect = Rect::new(cx - shown / 2.0, cy - line / 2.0, shown, line);
            ui.p.text(&label, text_rect, style, a);
        }
    }
}

fn tray(ui: &mut Ui, rect: Rect) {
    let pal = *ui.pal;
    let t = *ui.t;
    let side = rect.w.min(rect.h) * 0.75;
    ui.icon_button(
        rect.centered(side, side),
        icons::EXPAND_LESS,
        t.icon.medium * 0.9,
        0.0,
        None,
        pal.outline,
        Action::ShowTrayBubble,
    );
}

fn digit_line(t: &crate::tokens::Tokens) -> f32 {
    t.font.large * 1.12
}

fn clock_height(ui: &Ui, fit: Fit) -> f32 {
    let t = ui.t;
    let c = &ui.config.bar.clock;
    let mut h = t.padding.small * 2.0 + digit_line(t) * 2.0 + t.spacing.extra_small;
    if c.show_icon && !fit.no_weekday {
        h += t.font.small * 1.25;
    }
    if c.show_date {
        h += t.font.normal * 1.4;
    }
    if c.show_seconds {
        h += t.font.normal * 1.2;
    }
    h
}

/// The weight of the bar clock's digits, hours and minutes alike.
const CLOCK_WEIGHT: f32 = 650.0;

enum ClockPiece {
    Text {
        text: String,
        style: TextStyle,
        line: f32,
        colour: Color,
    },
    Dots,
}

fn clock_pieces(ui: &Ui, weekday: bool, along: Along) -> Vec<ClockPiece> {
    let t = ui.t;
    let pal = ui.pal;
    let (hour_colour, _) = accents(ui);
    let c = &ui.config.bar.clock;
    let clock = ui.state.clock;
    let mut pieces = Vec::new();
    if weekday && c.show_icon && matches!(along, Along::Vertical) {
        let day = crate::state::format_date(clock.year, clock.month, clock.day, "ddd")
            .trim_end_matches('.')
            .to_uppercase();
        pieces.push(ClockPiece::Text {
            text: day.chars().take(3).collect(),
            style: TextStyle::new(t.font.small * 0.85).weight(700.0).center(),
            line: t.font.small * 1.25,
            colour: hour_colour,
        });
    }
    if c.show_date {
        pieces.push(ClockPiece::Text {
            text: clock.day.to_string(),
            style: TextStyle::new(t.font.normal).weight(500.0).center(),
            line: t.font.normal * 1.4,
            colour: pal.on_surface_variant,
        });
    }
    let twelve = ui.config.services.use_twelve_hour_clock;
    let size = t.font.large * 1.0;
    pieces.push(ClockPiece::Text {
        text: clock.hour_text(twelve),
        style: TextStyle::new(size).weight(CLOCK_WEIGHT).center(),
        line: digit_line(t),
        colour: hour_colour,
    });
    pieces.push(ClockPiece::Dots);
    pieces.push(ClockPiece::Text {
        text: format!("{:02}", clock.minute),
        style: TextStyle::new(size).weight(CLOCK_WEIGHT).center(),
        line: digit_line(t),
        colour: pal.on_surface,
    });
    if c.show_seconds {
        pieces.push(ClockPiece::Text {
            text: format!("{:02}", clock.second),
            style: TextStyle::new(t.font.normal).center(),
            line: t.font.normal * 1.2,
            colour: pal.on_surface_variant,
        });
    }
    pieces
}

fn clock_piece_length(ui: &mut Ui, piece: &ClockPiece, along: Along) -> f32 {
    let (text, style, line) = match piece {
        ClockPiece::Text {
            text, style, line, ..
        } => (text, *style, *line),
        ClockPiece::Dots => return ui.t.spacing.extra_small,
    };
    let (tw, _) = ui.p.measure(text, style);
    match along {
        Along::Vertical => line,
        Along::Horizontal => tw.max(line) + 8.0,
    }
}

fn clock_length(ui: &mut Ui) -> f32 {
    let pieces = clock_pieces(ui, false, Along::Horizontal);
    let len: f32 = pieces
        .iter()
        .map(|piece| clock_piece_length(ui, piece, Along::Horizontal))
        .sum();
    ui.t.padding.small * 2.0 + len
}

fn clock(ui: &mut Ui, rect: Rect, fit: Fit, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (hour_colour, _) = accents(ui);
    let minute_colour = pal.on_surface;
    ui.button(
        rect,
        t.rounding.large,
        pal.on_surface,
        Action::ToggleDashboard,
    );
    let mut pos = along.span(rect).0 + t.padding.small;
    // A piece of the clock, `len` long along the bar.
    let segment = |pos: &mut f32, len: f32| -> Rect {
        let r = match along {
            Along::Vertical => Rect::new(rect.x, *pos, rect.w, len),
            Along::Horizontal => Rect::new(*pos, rect.y, len, rect.h),
        };
        *pos += len;
        r
    };
    let (cx, cy) = rect.center();
    for piece in clock_pieces(ui, !fit.no_weekday, along) {
        let len = clock_piece_length(ui, &piece, along);
        let slot = segment(&mut pos, len);
        match piece {
            ClockPiece::Text {
                text,
                style,
                colour,
                ..
            } => ui.p.text(&text, slot, style, colour),
            ClockPiece::Dots => match along {
                Along::Vertical => {
                    let dot_y = slot.y + slot.h / 2.0;
                    ui.p.circle(cx - 4.0, dot_y, 1.8, hour_colour);
                    ui.p.circle(cx + 4.0, dot_y, 1.8, minute_colour);
                }
                Along::Horizontal => {
                    let dot_x = slot.x + slot.w / 2.0;
                    ui.p.circle(dot_x, cy - 4.0, 1.8, hour_colour);
                    ui.p.circle(dot_x, cy + 4.0, 1.8, minute_colour);
                }
            },
        }
    }
}

#[derive(Clone, Copy)]
enum Status {
    Lock,
    Audio,
    Microphone,
    KbLayout,
    Network,
    Bluetooth,
    Battery,
}

fn statuses(ui: &Ui) -> Vec<Status> {
    ui.config
        .bar
        .status_icons
        .iter()
        .filter(|e| e.enabled)
        .filter_map(|e| {
            Some(match e.id.as_str() {
                "lockStatus" if ui.state.caps_lock || ui.state.num_lock => Status::Lock,
                "audio" => Status::Audio,
                "microphone" => Status::Microphone,
                "kbLayout" if ui.state.keyboard.code().is_some() => Status::KbLayout,
                "network" => Status::Network,
                "bluetooth" if ui.state.bluetooth.is_some() => Status::Bluetooth,
                "battery" if ui.state.battery.is_some() => Status::Battery,
                _ => return None,
            })
        })
        .collect()
}

/// Height of one status row; the battery capsule is taller.
fn status_row(t: &crate::tokens::Tokens, status: Status, along: Along, keyboard_w: f32) -> f32 {
    match (status, along) {
        // Standing: the capsule with the percentage under it.
        (Status::Battery, Along::Vertical) => {
            t.icon.small * 1.1 + t.spacing.extra_small + t.font.small * 1.3
        }
        // Lying down: the capsule, its terminal, then the percentage.
        (Status::Battery, Along::Horizontal) => {
            t.icon.small * 1.1 + 3.0 + t.spacing.extra_small * 2.0 + t.font.small * 1.7
        }
        (Status::KbLayout, Along::Horizontal) => {
            t.icon.small.max(keyboard_w + t.padding.small) + t.spacing.small
        }
        _ => t.icon.small + t.spacing.small,
    }
}

fn keyboard_style(t: &crate::tokens::Tokens, code: &str) -> TextStyle {
    let size = if code.len() > 2 {
        t.font.small * 0.95
    } else {
        t.font.smaller
    };
    TextStyle::new(size).weight(700.0).center()
}

fn keyboard_width(ui: &mut Ui) -> f32 {
    let code = ui.state.keyboard.code().unwrap_or_default();
    let (w, _) = ui.p.measure(code, keyboard_style(ui.t, code));
    w
}

fn status_height(ui: &Ui, along: Along, keyboard_w: f32) -> f32 {
    let t = ui.t;
    let shown = statuses(ui);
    // With nothing to show, the group takes no place.
    if shown.is_empty() {
        return 0.0;
    }
    let rows: f32 = shown
        .iter()
        .map(|&s| status_row(t, s, along, keyboard_w))
        .sum();
    rows.max(t.icon.small) + t.padding.medium * 2.0
}

pub fn network_icon(network: Option<Network>) -> char {
    match network {
        Some(Network::Ethernet) => icons::LAN,
        Some(Network::Wifi { bars, .. }) => match bars {
            0 => icons::SIGNAL_WIFI_0_BAR,
            1 => icons::NETWORK_WIFI_1_BAR,
            2 => icons::NETWORK_WIFI_2_BAR,
            3 => icons::NETWORK_WIFI_3_BAR,
            _ => icons::SIGNAL_WIFI_4_BAR,
        },
        Some(Network::Offline) | None => icons::WIFI_OFF,
    }
}

pub fn volume_icon(percent: f32, muted: bool) -> char {
    if muted {
        icons::VOLUME_OFF
    } else if percent >= 0.5 {
        icons::VOLUME_UP
    } else if percent > 0.0 {
        icons::VOLUME_DOWN
    } else {
        icons::VOLUME_MUTE
    }
}

/// A lightning bolt in a unit square, standing.
const BOLT: [(f32, f32); 6] = [
    (0.62, 0.0),
    (0.08, 0.58),
    (0.46, 0.58),
    (0.38, 1.0),
    (0.92, 0.40),
    (0.54, 0.40),
];

/// The battery as a capsule of liquid: standing on a vertical bar, with the
/// percentage under it; lying down on a horizontal one, with the percentage
/// beside it.
fn battery_capsule(ui: &mut Ui, area: Rect, percent: u8, charging: bool, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let low = percent <= 15 && !charging;
    let (from, to) = if low { (pal.error, pal.error) } else { (b, a) };
    let long = t.icon.small * 1.1;
    let thick = long * 0.58;
    let standing = along == Along::Vertical;
    let (cx, cy) = area.center();
    let (body, nub) = if standing {
        let body = Rect::new(
            cx - thick / 2.0,
            area.y + t.spacing.extra_small,
            thick,
            long,
        );
        let nub = Rect::new(cx - thick * 0.2, body.y - 2.5, thick * 0.4, 3.0);
        (body, nub)
    } else {
        let body = Rect::new(
            area.x + t.spacing.extra_small,
            cy - thick / 2.0,
            long,
            thick,
        );
        let nub = Rect::new(body.right() - 0.5, cy - thick * 0.2, 3.0, thick * 0.4);
        (body, nub)
    };
    // Terminal nub, shell, then the liquid.
    ui.p.rect(nub, 1.5, pal.outline);
    ui.p.rect(body, thick * 0.3, pal.surface_container_highest);
    let inner = body.inset(2.5);
    let fill = f32::from(percent.min(100)) / 100.0;
    let level = if standing { inner.h } else { inner.w } * fill;
    // The charger just plugged in or out: a few seconds of animation.
    let plug = crate::modules::battery::plug_phase(ui.state, ui.now);
    if let Some((plugged, t)) = plug {
        let fade = (1.0 - t).powf(0.6);
        let colour = if plugged { a } else { pal.outline };
        ui.p.glow(
            body,
            thick * 0.3,
            colour.with_alpha(0.55 * fade),
            6.0 + 4.0 * fade,
        );
    }
    if level > 0.5 {
        // Filling up from the bottom, or from the left.
        let liquid = if standing {
            Rect::new(inner.x, inner.bottom() - level, inner.w, level)
        } else {
            Rect::new(inner.x, inner.y, level, inner.h)
        };
        let radius = (inner.w.min(inner.h) * 0.3).min(level / 2.0);
        ui.p.rect_gradient(liquid, radius, from, to);
        // Plugged in: light runs along the liquid, twice.
        if let Some((true, t)) = plug {
            let run = (t * 2.0).fract();
            let clear = Color::rgba(1.0, 1.0, 1.0, 0.0);
            let light = Color::rgba(1.0, 1.0, 1.0, 0.55 * (1.0 - t));
            ui.p.clip(liquid);
            if standing {
                let band = inner.h * 0.35;
                let top = inner.bottom() - run * (inner.h + band);
                ui.p.rect_vgradient(Rect::new(inner.x, top, inner.w, band), 0.0, clear, light);
            } else {
                let band = inner.w * 0.35;
                let left = inner.x - band + run * (inner.w + band);
                ui.p.rect_gradient(Rect::new(left, inner.y, band, inner.h), 0.0, clear, light);
            }
            ui.p.unclip();
        }
    }
    // The bolt: beats in when plugged in, shrinks away when plugged out.
    let bolt = match plug {
        Some((true, t)) => Some(1.0 + 0.3 * (-((t - 0.08) * 14.0).powi(2)).exp()),
        Some((false, t)) => Some((1.0 - t * 3.0).max(0.0)),
        None => charging.then_some(1.0),
    };
    if let Some(scale) = bolt.filter(|s| *s > 0.01) {
        let (lx, ly) = body.center();
        // A small bolt lying along the battery, inside it, as light or dark
        // as what is under it asks.
        let tall = thick * 1.02 * scale;
        let points = BOLT.map(|(x, y)| {
            let (x, y) = ((x - 0.5) * tall * 0.72, (y - 0.5) * tall * 1.25);
            if standing {
                (lx + x, ly + y)
            } else {
                (lx + y, ly - x)
            }
        });
        // Dark on bright liquid, white on dark; where there is little
        // liquid, as the text.
        let light = 0.2126 * (from.r + to.r) + 0.7152 * (from.g + to.g) + 0.0722 * (from.b + to.b);
        let ink = if fill <= 0.5 {
            pal.on_surface
        } else if light > 0.9 {
            Color::rgba(0.06, 0.06, 0.07, 1.0)
        } else {
            Color::rgba(1.0, 1.0, 1.0, 1.0)
        };
        ui.p.shape(&points, ink, ink, None);
    }
    let label = if standing {
        Rect::new(area.x, body.bottom() + 2.0, area.w, t.font.small * 1.3)
    } else {
        let x = nub.right() + t.spacing.extra_small;
        Rect::new(x, area.y, (area.right() - x).max(0.0), area.h)
    };
    ui.p.text(
        &percent.to_string(),
        label,
        TextStyle::new(t.font.small * 0.85).weight(700.0).center(),
        if low { pal.error } else { pal.on_surface },
    );
}

fn status_icons(ui: &mut Ui, rect: Rect, state: &mut BarState, along: Along, keyboard_w: f32) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, _) = accents(ui);
    ui.p.rect(rect, t.full, ui.layer);
    let mut pos = along.span(rect).0 + t.padding.medium;
    for status in statuses(ui) {
        let len = status_row(&t, status, along, keyboard_w);
        let (cell, cx, cy) = match along {
            Along::Vertical => (
                Rect::new(rect.x, pos, rect.w, len),
                rect.center().0,
                pos + t.icon.small / 2.0,
            ),
            Along::Horizontal => (
                Rect::new(pos, rect.y, len, rect.h),
                pos + t.icon.small / 2.0,
                rect.center().1,
            ),
        };
        match status {
            Status::Lock => {
                ui.p.icon(icons::KEYBOARD_CAPSLOCK, cx, cy, t.icon.small, 1.0, a);
            }
            Status::Audio => {
                let (percent, muted) = ui
                    .state
                    .volume
                    .map_or((0.0, true), |v| (f32::from(v.percent) / 100.0, v.muted));
                ui.p.icon(volume_icon(percent, muted), cx, cy, t.icon.small, 1.0, a);
                ui.click(cell, Action::ToggleMute);
            }
            Status::Microphone => {
                ui.p.icon(icons::MIC, cx, cy, t.icon.small, 1.0, a);
                ui.click(cell, Action::OpenSoundSettings);
            }
            Status::KbLayout => {
                let code = ui.state.keyboard.code().unwrap_or_default();
                let slot = match along {
                    Along::Vertical => cell,
                    Along::Horizontal => {
                        Rect::new(cell.x, cell.y, cell.w - t.spacing.small, cell.h)
                    }
                };
                ui.p.text(code, slot, keyboard_style(&t, code), a);
                // The languages come out beside it.
                state.keyboard = Some(cell);
                ui.click(cell, Action::ToggleKeyboard);
            }
            Status::Network => {
                let online = !matches!(ui.state.network, Some(Network::Offline) | None);
                let colour = if online { a } else { pal.outline };
                let icon = network_icon(ui.state.network);
                ui.p.icon(icon, cx, cy, t.icon.small, 1.0, colour);
                // The Wi-Fi panel comes out beside it.
                state.network = Some(cell);
                ui.click(cell, Action::ToggleWifi);
            }
            Status::Bluetooth => {
                let (icon, colour) = if ui.state.bluetooth == Some(true) {
                    (icons::BLUETOOTH, a)
                } else {
                    (icons::BLUETOOTH_DISABLED, pal.outline)
                };
                ui.p.icon(icon, cx, cy, t.icon.small, 1.0, colour);
                // The Bluetooth panel comes out beside it.
                state.bluetooth = Some(cell);
                ui.click(cell, Action::ToggleBluetooth);
            }
            Status::Battery => {
                if let Some(battery) = ui.state.battery {
                    battery_capsule(ui, cell, battery.percent, battery.charging, along);
                    state.battery = Some(cell);
                    ui.click(cell, Action::ToggleBattery);
                }
            }
        }
        pos += len;
    }
}

/// The user's picture in a gradient ring, brighter under the pointer.
pub fn avatar(
    ui: &mut Ui,
    shape: Rect,
    picture: &norbanner_shell::icons::IconImage,
    (a, b): (Color, Color),
    hovered: bool,
) {
    let side = shape.w;
    ui.p.glow(
        shape,
        side / 2.0,
        a.with_alpha(if hovered { 0.75 } else { 0.2 }),
        if hovered { 12.0 } else { 5.0 },
    );
    ui.p.rect_gradient(shape, side / 2.0, a, b);
    let inner = shape.inset((side * 0.07).max(2.0));
    ui.p.image(
        crate::state::image_key("avatar"),
        picture,
        inner,
        inner.w / 2.0,
    );
}

/// The power button: the user's picture in a ring, or, without
/// one, a dark well with the power symbol drawn in. The pointer over it
/// opens the control centre beside it; a click keeps it open.
pub fn power_button(ui: &mut Ui, rect: Rect) {
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let hovered = ui.hovered(rect);
    ui.click(rect, Action::ToggleSession);
    let side = rect.w.min(rect.h) * 0.9;
    let shape = rect.centered(side, side);
    let (cx, cy) = shape.center();
    if let Some(picture) = ui.state.avatar.clone() {
        avatar(ui, shape, &picture, (a, b), hovered);
        return;
    }
    // A gradient ring around a dark well; under the pointer the well turns
    // to the error colour, warning that this ends the session.
    let (inner, ink, ink2) = if hovered {
        ui.p.glow(shape, side / 2.0, pal.error, 10.0);
        (pal.error_container, pal.error, pal.error)
    } else {
        (pal.surface_container_high, a, b)
    };
    ui.p.rect_gradient(shape, side / 2.0, a, b);
    ui.p.circle(cx, cy, side / 2.0 - 2.5, inner);
    // The power symbol, drawn: an open ring and a stem through its gap.
    let r = side * 0.24;
    let stroke = (side * 0.075).max(2.0);
    let gap = 0.75;
    ui.p.arc(
        cx,
        cy,
        r,
        gap,
        std::f32::consts::TAU - gap * 2.0,
        stroke,
        ink,
    );
    ui.p.rect(
        Rect::new(cx - stroke / 2.0, cy - r * 1.3, stroke, r * 1.1),
        stroke / 2.0,
        ink2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_windows_fit_the_badge() {
        assert_eq!(count_label(2), "2");
        assert_eq!(count_label(9), "9");
        assert_eq!(count_label(23), "9+");
    }

    #[test]
    fn the_axis_follows_the_bar_shape() {
        let tall = Rect::new(0.0, 0.0, 40.0, 800.0);
        let wide = Rect::new(0.0, 0.0, 800.0, 40.0);
        assert!(matches!(Along::of(tall), Along::Vertical));
        assert!(matches!(Along::of(wide), Along::Horizontal));
        assert_eq!(Along::Vertical.span(tall), (0.0, 800.0));
        assert_eq!(Along::Horizontal.span(wide), (0.0, 800.0));
    }

    #[test]
    fn fit_levels_keep_weather_and_reduce_optional_content() {
        let levels = Fit::levels(3);
        assert_eq!(levels.len(), 6);
        assert_eq!(
            (levels[0].max_tiles, levels[0].no_weekday, levels[0].no_tray),
            (3, false, false)
        );
        assert_eq!(
            (levels[1].max_tiles, levels[1].no_weekday, levels[1].no_tray),
            (3, true, false)
        );
        assert_eq!(
            (levels[2].max_tiles, levels[2].no_weekday, levels[2].no_tray),
            (3, true, true)
        );
        assert_eq!(
            levels
                .iter()
                .skip(3)
                .map(|fit| fit.max_tiles)
                .collect::<Vec<_>>(),
            vec![2, 1, 0]
        );
    }

    fn tokens() -> crate::tokens::Tokens {
        crate::tokens::Tokens::new(&norbanner_config::Config::default())
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_claude_quota_label_is_the_window_then_its_percent() {
        assert_eq!(quota_label("7d", "27%"), "7d 27%");
        assert_eq!(quota_label("5h", "100%"), "5h 100%");
    }

    #[test]
    fn the_claude_quota_takes_no_room_without_a_window() {
        let t = tokens();
        assert_eq!(quota_length(&t, false, &[]), 0.0);
        assert_eq!(quota_length(&t, true, &[]), 0.0);
    }

    #[test]
    fn the_claude_quota_has_its_icon_then_each_window_along_a_top_bar() {
        let t = tokens();
        let (pad, gap) = (t.padding.small, t.spacing.small);
        let one = quota_length(&t, false, &[40.0]);
        assert!(close(
            one,
            pad * 2.0 + t.icon.small + gap + 40.0 + QUOTA_SLACK
        ));
        let two = quota_length(&t, false, &[40.0, 30.0]);
        assert!(close(two, one + gap + 30.0 + QUOTA_SLACK));
    }

    #[test]
    fn the_claude_quota_stacks_each_window_on_a_side_bar() {
        let t = tokens();
        let (pad, gap) = (t.padding.small, t.spacing.small);
        let stacked = quota_text_line(&t) * 2.0 + QUOTA_LINE;
        let one = quota_length(&t, true, &[40.0]);
        assert!(close(one, pad * 2.0 + t.icon.small + gap + stacked));
        assert_eq!(quota_length(&t, true, &[90.0]), one);
        let two = quota_length(&t, true, &[40.0, 90.0]);
        assert!(close(two, one + gap + stacked));
    }

    #[test]
    fn the_claude_quota_pieces_end_where_its_length_does() {
        let t = tokens();
        let pad = t.padding.small;
        for vertical in [false, true] {
            let widths = [42.0, 51.5];
            let length = quota_length(&t, vertical, &widths);
            let slots = layout::flex(
                &quota_items(&t, vertical, &widths),
                10.0 + pad,
                length - pad * 2.0,
                t.spacing.small,
                Justify::Start,
            );
            let ends: Vec<f32> = slots.iter().flatten().map(|(at, len)| at + len).collect();
            assert_eq!(ends.len(), 3);
            assert!(close(ends[2] + pad, 10.0 + length));
        }
    }

    #[test]
    fn a_wide_keyboard_code_widens_its_cell_only_on_a_horizontal_bar() {
        let t = crate::tokens::Tokens::new(&norbanner_config::Config::default());
        let icon_cell = t.icon.small + t.spacing.small;
        let wide = t.icon.small * 2.0;
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Horizontal, 0.0),
            icon_cell
        );
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Horizontal, wide),
            wide + t.padding.small + t.spacing.small
        );
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Vertical, wide),
            icon_cell
        );
    }
}
