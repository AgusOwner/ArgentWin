//! Full-screen moments, one retro arcade look: **Star Play** while the
//! shell starts, and the "Game Over" family while the session ends. Each
//! can be turned off in Settings → Appearance → Animations.
//!
//! Star Play: an arcade title screen (stars racing at you over pure black,
//! "STAR PLAY" in pixel letters and a PLAY button). A five-second countdown starts on its own; PLAY (a click, or
//! Enter or Space) goes in at once. Going in, the stars warp and the screen
//! breaks into pixels that clear away to the desktop. The countdown counts
//! from the moment the shell started, so nothing can restart it, and the
//! desktop never shows before it ends or PLAY is pressed.
//!
//! Game Over and its kin: the screen goes black and the words appear
//! through interference (colour split, slices that jump sideways, scan
//! lines and noise), then it switches off like an old tube: a bright line,
//! a dot, black. Shutting down says GAME OVER, restarting NEW GAME, signing
//! out PLAYER OUT and sleeping PAUSE.

use std::{f32::consts::TAU, time::Instant};

use argentwin_core::geom::Rect;
use argentwin_theme::Color;

use crate::{
    actions::Action,
    render::paint::{Painter, TextStyle},
    strings::word,
    ui::Ui,
};

/// Star Play: the screen powering on and the title arriving, in seconds.
pub const ENTRANCE: f32 = 0.9;
/// Then the countdown, in seconds.
pub const COUNTDOWN: f32 = 5.0;
/// Going in: the warp and the pixels clearing, in seconds.
pub const ENTER: f32 = 1.0;
/// How long a Game Over lasts before the session action.
pub const OUTRO: f32 = 3.4;

/// How a session ends, for its farewell screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Farewell {
    Shutdown,
    Restart,
    Logout,
    Sleep,
}

impl Farewell {
    fn headline(self) -> &'static str {
        match self {
            Self::Shutdown => "GAME OVER",
            Self::Restart => "NEW GAME",
            Self::Logout => "PLAYER OUT",
            Self::Sleep => "PAUSE",
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::Shutdown => "shutting_down",
            Self::Restart => "restarting",
            Self::Logout => "signing_out",
            Self::Sleep => "going_to_sleep",
        }
    }
}

/// What fills the screen, and since when.
#[derive(Clone, Copy, Debug)]
pub enum Overlay {
    /// The start screen: CONTINUE? YES (ArgentWin) or NO (plain Windows).
    /// `pressed` once YES was chosen; `no` while NO is selected, which
    /// holds the countdown.
    StarPlay {
        start: Instant,
        pressed: Option<Instant>,
        no: bool,
    },
    /// The session ending.
    Bye(Instant, Farewell),
}

impl Overlay {
    /// Star Play from now.
    pub fn star_play() -> Self {
        Self::StarPlay {
            start: Instant::now(),
            pressed: None,
            no: false,
        }
    }

    /// Star Play with the other answer selected. The countdown starts over,
    /// and stays still while NO is selected.
    #[must_use]
    pub fn toggled(self, now: Instant) -> Self {
        match self {
            Self::StarPlay {
                pressed: None, no, ..
            } => Self::StarPlay {
                start: now
                    .checked_sub(std::time::Duration::from_secs_f32(ENTRANCE))
                    .unwrap_or(now),
                pressed: None,
                no: !no,
            },
            other => other,
        }
    }

    /// Star Play with NO selected.
    pub fn says_no(self) -> bool {
        matches!(self, Self::StarPlay { no: true, .. })
    }

    /// Seconds since it started.
    pub fn elapsed(self, now: Instant) -> f32 {
        let (Self::StarPlay { start, .. } | Self::Bye(start, _)) = self;
        now.saturating_duration_since(start).as_secs_f32()
    }

    /// The longest it can last.
    pub fn length(self) -> f32 {
        match self {
            Self::StarPlay { .. } => ENTRANCE + COUNTDOWN + ENTER,
            Self::Bye(..) => OUTRO,
        }
    }

    /// Star Play only: seconds since going in began (PLAY, or the end of
    /// the countdown), or `None` while it still waits.
    pub fn entering(self, now: Instant) -> Option<f32> {
        match self {
            Self::StarPlay { pressed, no, .. } => {
                let t = self.elapsed(now);
                match pressed {
                    Some(at) => Some(now.saturating_duration_since(at).as_secs_f32()),
                    // NO selected: no countdown runs out.
                    None if no => None,
                    None => (t >= ENTRANCE + COUNTDOWN).then_some(t - ENTRANCE - COUNTDOWN),
                }
            }
            Self::Bye(..) => None,
        }
    }

    /// Star Play still waiting for PLAY.
    pub fn waiting(self, now: Instant) -> bool {
        matches!(self, Self::StarPlay { .. }) && self.entering(now).is_none()
    }

    pub fn done(self, now: Instant) -> bool {
        match self {
            Self::StarPlay { .. } => self.entering(now).is_some_and(|e| e >= ENTER),
            Self::Bye(..) => self.elapsed(now) >= OUTRO,
        }
    }
}

/// A stable pseudo-random number in 0–1 for `(i, salt)`.
fn rnd(i: u32, salt: u32) -> f32 {
    let mut h = i
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

/// 0 before `from`, 1 after `to`, smooth between.
fn ramp(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 1 − (1 − x)³: fast, then settling.
fn out_cubic(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

pub fn draw(ui: &mut Ui, r: Rect, overlay: Overlay, now: Instant) {
    let t = overlay.elapsed(now);
    match overlay {
        Overlay::StarPlay { no, .. } => star_play(ui, r, t, overlay.entering(now), no),
        Overlay::Bye(_, farewell) => outro(ui, r, t, farewell),
    }
}

// ---- pixel letters ---------------------------------------------------------

/// A 5×7 pixel font: each glyph seven rows of five bits, top first.
fn glyph(c: char) -> Option<[&'static str; 7]> {
    let c = match c.to_ascii_uppercase() {
        'Á' | 'À' | 'Â' | 'Ã' | 'á' | 'à' | 'â' | 'ã' => 'A',
        'É' | 'È' | 'Ê' | 'é' | 'è' | 'ê' => 'E',
        'Í' | 'í' => 'I',
        'Ó' | 'Ô' | 'Õ' | 'ó' | 'ô' | 'õ' => 'O',
        'Ú' | 'Ü' | 'ú' | 'ü' => 'U',
        'Ñ' | 'ñ' => 'N',
        'Ç' | 'ç' => 'C',
        c => c,
    };
    Some(match c {
        'A' => [
            "01110", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'B' => [
            "11110", "10001", "10001", "11110", "10001", "10001", "11110",
        ],
        'C' => [
            "01110", "10001", "10000", "10000", "10000", "10001", "01110",
        ],
        'D' => [
            "11110", "10001", "10001", "10001", "10001", "10001", "11110",
        ],
        'E' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "11111",
        ],
        'F' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "10000",
        ],
        'G' => [
            "01110", "10001", "10000", "10111", "10001", "10001", "01111",
        ],
        'H' => [
            "10001", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'I' => [
            "01110", "00100", "00100", "00100", "00100", "00100", "01110",
        ],
        'J' => [
            "00111", "00010", "00010", "00010", "00010", "10010", "01100",
        ],
        'K' => [
            "10001", "10010", "10100", "11000", "10100", "10010", "10001",
        ],
        'L' => [
            "10000", "10000", "10000", "10000", "10000", "10000", "11111",
        ],
        'M' => [
            "10001", "11011", "10101", "10101", "10001", "10001", "10001",
        ],
        'N' => [
            "10001", "10001", "11001", "10101", "10011", "10001", "10001",
        ],
        'O' => [
            "01110", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'P' => [
            "11110", "10001", "10001", "11110", "10000", "10000", "10000",
        ],
        'Q' => [
            "01110", "10001", "10001", "10001", "10101", "10010", "01101",
        ],
        'R' => [
            "11110", "10001", "10001", "11110", "10100", "10010", "10001",
        ],
        'S' => [
            "01111", "10000", "10000", "01110", "00001", "00001", "11110",
        ],
        'T' => [
            "11111", "00100", "00100", "00100", "00100", "00100", "00100",
        ],
        'U' => [
            "10001", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'V' => [
            "10001", "10001", "10001", "10001", "10001", "01010", "00100",
        ],
        'W' => [
            "10001", "10001", "10001", "10101", "10101", "10101", "01010",
        ],
        'X' => [
            "10001", "10001", "01010", "00100", "01010", "10001", "10001",
        ],
        'Y' => [
            "10001", "10001", "01010", "00100", "00100", "00100", "00100",
        ],
        'Z' => [
            "11111", "00001", "00010", "00100", "01000", "10000", "11111",
        ],
        '0' => [
            "01110", "10001", "10011", "10101", "11001", "10001", "01110",
        ],
        '1' => [
            "00100", "01100", "00100", "00100", "00100", "00100", "01110",
        ],
        '2' => [
            "01110", "10001", "00001", "00010", "00100", "01000", "11111",
        ],
        '3' => [
            "11111", "00010", "00100", "00010", "00001", "10001", "01110",
        ],
        '4' => [
            "00010", "00110", "01010", "10010", "11111", "00010", "00010",
        ],
        '5' => [
            "11111", "10000", "11110", "00001", "00001", "10001", "01110",
        ],
        '6' => [
            "00110", "01000", "10000", "11110", "10001", "10001", "01110",
        ],
        '7' => [
            "11111", "00001", "00010", "00100", "01000", "01000", "01000",
        ],
        '8' => [
            "01110", "10001", "10001", "01110", "10001", "10001", "01110",
        ],
        '9' => [
            "01110", "10001", "10001", "01111", "00001", "00010", "01100",
        ],
        '!' => [
            "00100", "00100", "00100", "00100", "00100", "00000", "00100",
        ],
        '?' => [
            "01110", "10001", "00001", "00010", "00100", "00000", "00100",
        ],
        '.' => [
            "00000", "00000", "00000", "00000", "00000", "01100", "01100",
        ],
        ':' => [
            "00000", "01100", "01100", "00000", "01100", "01100", "00000",
        ],
        '-' => [
            "00000", "00000", "00000", "11111", "00000", "00000", "00000",
        ],
        '>' => [
            "01000", "00100", "00010", "00001", "00010", "00100", "01000",
        ],
        _ => return None,
    })
}

/// How wide `text` is in pixel letters of `cell`-sized pixels.
fn pixel_width(text: &str, cell: f32) -> f32 {
    let n = text.chars().count() as f32;
    (n * 6.0 - 1.0).max(0.0) * cell
}

/// `text` in pixel letters with no gaps between the pixels, centred on
/// `cx`, its top at `top`.
fn solid_text(p: &mut Painter, text: &str, cx: f32, top: f32, cell: f32, c: Color) {
    let block = cell + 0.5;
    let mut x = cx - pixel_width(text, cell) / 2.0;
    for ch in text.chars() {
        if let Some(rows) = glyph(ch) {
            for (row, bits) in rows.iter().enumerate() {
                for (col, bit) in bits.bytes().enumerate() {
                    if bit == b'1' {
                        p.rect(
                            Rect::new(x + col as f32 * cell, top + row as f32 * cell, block, block),
                            0.0,
                            c,
                        );
                    }
                }
            }
        }
        x += cell * 6.0;
    }
}

// ---- Star Play -------------------------------------------------------------
//
// A HUD on pure black: a frame of cut corners, glitch streaks, a grid floor
// running at you, the countdown in a bevelled box and YES / NO as bevelled
// buttons. White, with touches of red.

/// The red of the touches.
const RED: Color = Color::rgba(1.0, 0.16, 0.22, 1.0);
const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);
const BLACK: Color = Color::rgba(0.0, 0.0, 0.0, 1.0);

/// A star in pixels, nine wide.
const STAR: [&str; 9] = [
    "000010000",
    "000111000",
    "000111000",
    "111111111",
    "011111110",
    "001111100",
    "001111100",
    "011101110",
    "110000011",
];

/// `rows` of pixels centred on `cx`, their top at `top`.
fn pixel_bitmap(p: &mut Painter, rows: &[&str], cx: f32, top: f32, cell: f32, c: Color) {
    let w = rows.first().map_or(0, |row| row.len()) as f32 * cell;
    let block = cell + 0.5;
    for (row, bits) in rows.iter().enumerate() {
        for (col, bit) in bits.bytes().enumerate() {
            if bit == b'1' {
                p.rect(
                    Rect::new(
                        cx - w / 2.0 + col as f32 * cell,
                        top + row as f32 * cell,
                        block,
                        block,
                    ),
                    0.0,
                    c,
                );
            }
        }
    }
}

/// `r` with its corners cut by `cut`: an octagon, clockwise from the top left.
fn bevelled(r: Rect, cut: f32) -> [(f32, f32); 8] {
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    [
        (x0 + cut, y0),
        (x1 - cut, y0),
        (x1, y0 + cut),
        (x1, y1 - cut),
        (x1 - cut, y1),
        (x0 + cut, y1),
        (x0, y1 - cut),
        (x0, y0 + cut),
    ]
}

/// A bevelled box: filled with `fill`, rimmed with `rim` (width, colour).
fn bevelled_box(p: &mut Painter, r: Rect, cut: f32, fill: Color, rim: (f32, Color)) {
    let points = bevelled(r, cut);
    p.shape(&points, fill, fill, None);
    let mut closed = points.to_vec();
    closed.push(points[0]);
    p.polyline(&closed, rim.0, rim.1);
}

/// `n` slanted stripes, `h` tall, the first starting at `x`.
fn stripes(p: &mut Painter, x: f32, y: f32, h: f32, n: u32, c: Color) {
    let w = h * 0.5;
    for k in 0..n {
        let x = x + k as f32 * h * 1.05;
        p.shape(
            &[
                (x + h * 0.55, y),
                (x + h * 0.55 + w, y),
                (x + w, y + h),
                (x, y + h),
            ],
            c,
            c,
            None,
        );
    }
}

/// How wide [`stripes`] are.
fn stripes_width(h: f32, n: u32) -> f32 {
    (n as f32 - 1.0) * h * 1.05 + h * 1.05
}

/// A circle's rim.
fn ring(p: &mut Painter, cx: f32, cy: f32, radius: f32, width: f32, c: Color) {
    let points: Vec<(f32, f32)> = (0..=36)
        .map(|k| {
            let a = k as f32 / 36.0 * TAU;
            (cx + radius * a.cos(), cy + radius * a.sin())
        })
        .collect();
    p.polyline(&points, width, c);
}

/// The frame of the screen: corners cut and bracketed, edges faint, red
/// stripes by the top corners.
fn hud_frame(p: &mut Painter, r: Rect, s: f32) {
    let m = s * 0.03;
    let cut = s * 0.035;
    let lw = (s * 0.0022).max(1.5);
    let (x0, y0, x1, y1) = (r.x + m, r.y + m, r.right() - m, r.bottom() - m);
    let (ax, ay) = (r.w * 0.17, r.h * 0.17);
    let bright = WHITE.with_alpha(0.8);
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let (cx, cy) = (
            if sx > 0.0 { x0 } else { x1 },
            if sy > 0.0 { y0 } else { y1 },
        );
        p.polyline(
            &[
                (cx, cy + sy * ay),
                (cx, cy + sy * cut),
                (cx + sx * cut, cy),
                (cx + sx * ax, cy),
            ],
            lw,
            bright,
        );
    }
    // The faint rest of the edges, with a gap after each bracket.
    let faint = WHITE.with_alpha(0.22);
    let gap = s * 0.02;
    p.line((x0 + ax + gap, y0), (x1 - ax - gap, y0), lw * 0.7, faint);
    p.line((x0 + ax + gap, y1), (x1 - ax - gap, y1), lw * 0.7, faint);
    p.line((x0, y0 + ay + gap), (x0, y1 - ay - gap), lw * 0.7, faint);
    p.line((x1, y0 + ay + gap), (x1, y1 - ay - gap), lw * 0.7, faint);
    // Stripes: red at the top, white at the bottom.
    let h = s * 0.016;
    let n = 6;
    let inset = cut + s * 0.025;
    stripes(p, x0 + inset, y0 + s * 0.018, h, n, RED.with_alpha(0.9));
    stripes(
        p,
        x1 - inset - stripes_width(h, n),
        y0 + s * 0.018,
        h,
        n,
        RED.with_alpha(0.9),
    );
    stripes(
        p,
        x0 + inset,
        y1 - s * 0.018 - h,
        h,
        4,
        WHITE.with_alpha(0.5),
    );
    stripes(
        p,
        x1 - inset - stripes_width(h, 4),
        y1 - s * 0.018 - h,
        h,
        4,
        WHITE.with_alpha(0.5),
    );
}

/// A grid floor from `horizon` down, its lines coming at you.
fn grid_floor(p: &mut Painter, r: Rect, horizon: f32, t: f32, speed: f32) {
    let (cx, _) = r.center();
    let depth = r.bottom() - horizon;
    if depth <= 0.0 {
        return;
    }
    let lw = (r.h * 0.0012).max(1.0);
    let rows = 12;
    let run = (t * speed).fract();
    for k in 0..rows {
        let z = (k as f32 + run) / rows as f32;
        let y = horizon + depth * z * z;
        p.line(
            (r.x, y),
            (r.right(), y),
            lw,
            WHITE.with_alpha(0.03 + 0.17 * z),
        );
    }
    for k in -14..=14 {
        let k = k as f32;
        p.line(
            (cx + k * r.w * 0.035, horizon),
            (cx + k * r.w * 0.11, r.bottom()),
            lw,
            WHITE.with_alpha(0.12),
        );
    }
    // The far end fades into black.
    p.rect_vgradient(
        Rect::new(r.x, horizon - 1.0, r.w, depth * 0.4),
        0.0,
        BLACK,
        BLACK.with_alpha(0.0),
    );
}

/// Short broken streaks across the screen, white and some red, jumping a
/// few times a second.
fn glitch_streaks(p: &mut Painter, r: Rect, s: f32, t: f32) {
    for k in 0..22u32 {
        let tick = (t * 6.0) as u32 * 31 + k * 7;
        if rnd(tick, 58) < 0.3 {
            continue;
        }
        let y = r.y + r.h * rnd(k, 51);
        let len = r.w * (0.02 + 0.16 * rnd(tick, 52));
        let edge = r.w * 0.38 * rnd(tick, 54);
        let x = if rnd(k, 53) > 0.5 {
            r.x + edge
        } else {
            r.right() - len - edge
        };
        let thick = s * (0.0015 + 0.005 * rnd(tick, 55));
        let colour = if rnd(k, 56) > 0.75 { RED } else { WHITE };
        p.rect(
            Rect::new(x, y, len, thick),
            0.0,
            colour.with_alpha(0.06 + 0.3 * rnd(tick, 57)),
        );
    }
}

/// Lines running out from both sides of a centred thing of half-width
/// `half` at `y`, as speed lines.
fn side_lines(p: &mut Painter, cx: f32, y: f32, half: f32, s: f32, t: f32) {
    let lw = (s * 0.0018).max(1.2);
    for (k, dy) in [-0.012, 0.0, 0.012].into_iter().enumerate() {
        let k = k as u32;
        let len = s * (0.12 + 0.08 * rnd(k + (t * 4.0) as u32 * 5, 61));
        let alpha = [0.45, 0.85, 0.35][k as usize];
        for side in [-1.0f32, 1.0] {
            let from = cx + side * (half + s * 0.02);
            p.line(
                (from, y + dy * s),
                (from + side * len, y + dy * s),
                lw,
                WHITE.with_alpha(alpha),
            );
        }
    }
}

fn star_play(ui: &mut Ui, r: Rect, t: f32, entering: Option<f32>, no: bool) {
    match entering {
        Some(e) => tv_off(ui, r, e, |ui| star_play_scene(ui, r, t, Some(e), no)),
        None => {
            star_play_scene(ui, r, t, None, no);
            // Powering on like a tube: a line that opens to the whole screen.
            power_on(ui, r, out_cubic(t / 0.45));
        }
    }
}

/// Going in, as an old television switched off: the picture squeezed into
/// a bright line, the line into a dot, the dot gone; then the desktop.
fn tv_off(ui: &mut Ui, r: Rect, e: f32, picture: impl FnOnce(&mut Ui)) {
    let (cx, cy) = r.center();
    let s = r.w.min(r.h);
    let down = ramp(e, 0.04, 0.3);
    let across = ramp(e, 0.3, 0.5);
    let dot = ramp(e, 0.48, 0.68);
    let back = ramp(e, 0.7, 0.86);
    // Black behind it, until the desktop comes back at once.
    ui.p.rect(r, 0.0, BLACK.with_alpha(1.0 - back));
    // Faster and faster, as the tube lets go; brighter as it narrows.
    let sy = (1.0 - down * down).max(0.005);
    let sx = (1.0 - across * across).max(0.004);
    let light = down.powf(0.7);
    if across < 1.0 {
        let band = Rect::new(cx - r.w * sx / 2.0, cy - r.h * sy / 2.0, r.w * sx, r.h * sy);
        // Nothing reaches out of the narrowing picture.
        ui.p.clip(band);
        ui.p.push_scale_xy(sx, sy, cx, cy);
        picture(ui);
        ui.p.rect(r, 0.0, WHITE.with_alpha(0.92 * light));
        ui.p.pop_transform();
        ui.p.unclip();
        ui.p.glow(band, 0.0, WHITE.with_alpha(light), s * 0.035);
    }
    // The dot, glowing, then going out.
    if across > 0.6 && dot < 1.0 {
        let left = 1.0 - dot;
        ui.p.radial(
            cx,
            cy,
            s * 0.06 * left.max(0.25),
            &[
                (0.0, WHITE.with_alpha(0.75 * left)),
                (0.35, Color::rgba(0.85, 0.9, 1.0, 0.25 * left)),
                (1.0, WHITE.with_alpha(0.0)),
            ],
        );
        ui.p.circle(
            cx,
            cy,
            s * 0.005 * (0.3 + 0.7 * left),
            WHITE.with_alpha(left),
        );
    }
}

fn star_play_scene(ui: &mut Ui, r: Rect, t: f32, entering: Option<f32>, no: bool) {
    let (cx, cy) = r.center();
    let s = r.w.min(r.h);
    let lw = (s * 0.0022).max(1.5);
    let e = entering.unwrap_or(0.0);
    let going = entering.is_some();
    let scene = 1.0;
    // Going in: the stars streak as the picture goes.
    let warp = if going { out_cubic(e / 0.3) * 0.6 } else { 0.0 };
    let horizon = cy + s * 0.25;

    ui.p.faded(scene, |p| {
        p.rect(r, 0.0, BLACK);
        // Stars racing at you behind it all, faint; streaking, going in.
        let speed = 0.12 + warp * 1.6;
        let reach = (r.w * r.w + r.h * r.h).sqrt() * 0.55;
        for i in 0..120u32 {
            let angle = rnd(i, 1) * TAU;
            let z = (rnd(i, 2) + t * speed * (0.6 + rnd(i, 3))).fract();
            let depth = z * z;
            let (dx, dy) = (angle.cos(), angle.sin());
            let far = reach * depth;
            let (x, y) = (cx + dx * far, cy + dy * far);
            let size = (1.0 + 2.0 * depth) * (s / 1000.0).max(0.7);
            let alpha = ramp(z, 0.0, 0.25) * (0.2 + 0.35 * rnd(i, 4)) * (1.0 + warp);
            let colour = if rnd(i, 5) > 0.85 { RED } else { WHITE };
            if warp > 0.05 {
                let tail = reach * 0.25 * warp * depth;
                p.line(
                    (x - dx * tail, y - dy * tail),
                    (x, y),
                    size,
                    colour.with_alpha(alpha),
                );
            } else {
                p.rect(Rect::new(x, y, size, size), 0.0, colour.with_alpha(alpha));
            }
        }
        grid_floor(p, r, horizon, t, 0.5 + warp * 3.0);
        glitch_streaks(p, r, s, t);
        hud_frame(p, r, s);

        // The star and STAR PLAY dropping in, glitching: a red copy split
        // off to one side, a faint white one to the other.
        let arrive = out_cubic(ramp(t, 0.35, ENTRANCE));
        let lift = (1.0 - arrive) * -s * 0.25 - warp * s * 0.05;
        let tick = (t * 9.0) as u32;
        let jump = if rnd(tick, 41) > 0.7 {
            1.0 + 2.5 * rnd(tick, 42)
        } else {
            1.0
        };
        let shake = if rnd(tick, 43) > 0.85 {
            s * 0.012 * (rnd(tick, 44) - 0.5)
        } else {
            0.0
        };
        let title = "STAR PLAY";
        let cell = (r.w * 0.7 / (6.0 * title.len() as f32)).min(s * 0.017);
        let title_top = cy - s * 0.29 + lift;
        let split = cell * 0.35 * jump;
        let star_cell = s * 0.009;
        let star_top = title_top - star_cell * 9.0 - s * 0.035;
        p.faded(arrive, |p| {
            pixel_bitmap(
                p,
                &STAR,
                cx - split + shake,
                star_top,
                star_cell,
                RED.with_alpha(0.85),
            );
            pixel_bitmap(p, &STAR, cx + shake, star_top, star_cell, WHITE);
            side_lines(
                p,
                cx,
                star_top + star_cell * 4.5,
                star_cell * 4.5 + s * 0.03,
                s,
                t,
            );
            solid_text(
                p,
                title,
                cx - split + shake,
                title_top,
                cell,
                RED.with_alpha(0.8),
            );
            solid_text(
                p,
                title,
                cx + split + shake,
                title_top,
                cell,
                WHITE.with_alpha(0.22),
            );
            solid_text(p, title, cx + shake, title_top, cell, WHITE);
        });
    });

    // CONTINUE?, the countdown in its box, then YES (ArgentWin) or NO
    // (plain Windows): these answer the pointer and the arrows.
    let shown = ramp(t, 0.6, ENTRANCE) * scene;
    if shown <= 0.0 {
        return;
    }
    let small = s * 0.0034;
    let ask_cell = s * 0.0068;
    let ask_top = cy - s * 0.135;
    let ask = word("star_continue");
    let left = (COUNTDOWN - (t - ENTRANCE).max(0.0)).max(0.0);
    let seconds = left.ceil() as u32;
    let box_r = Rect::new(cx - s * 0.13, cy - s * 0.03, s * 0.26, s * 0.095);
    let box_cut = s * 0.022;
    ui.p.faded(shown, |p| {
        solid_text(p, ask, cx, ask_top, ask_cell, WHITE.with_alpha(0.92));
        // A line to each side of the question.
        let half = pixel_width(ask, ask_cell) / 2.0 + s * 0.025;
        let y = ask_top + ask_cell * 3.5;
        for side in [-1.0f32, 1.0] {
            p.line(
                (cx + side * half, y),
                (cx + side * (half + s * 0.07), y),
                lw * 0.8,
                WHITE.with_alpha(0.6),
            );
        }

        // The countdown, held on NO.
        side_lines(p, cx, box_r.y + box_r.h / 2.0, box_r.w / 2.0, s, t);
        p.glow(box_r, box_cut, WHITE.with_alpha(0.25), s * 0.012);
        bevelled_box(
            p,
            box_r,
            box_cut,
            BLACK.with_alpha(0.88),
            (lw * 1.3, WHITE.with_alpha(0.95)),
        );
        let inner = box_r.inset(s * 0.008);
        let points = bevelled(inner, box_cut * 0.7);
        p.polyline(
            &[points[7], points[0], points[1]],
            lw * 0.7,
            WHITE.with_alpha(0.3),
        );
        let digit_cell = s * 0.0085;
        let digit_top = box_r.y + (box_r.h - digit_cell * 7.0) / 2.0;
        if no {
            solid_text(p, "--", cx, digit_top, digit_cell, WHITE.with_alpha(0.45));
        } else {
            let number = seconds.max(if going { 0 } else { 1 }).to_string();
            let w = pixel_width(&number, digit_cell);
            solid_text(p, &number, cx - s * 0.012, digit_top, digit_cell, WHITE);
            solid_text(
                p,
                "S",
                cx - s * 0.012 + w / 2.0 + s * 0.022,
                digit_top + digit_cell * 7.0 - small * 1.2 * 7.0,
                small * 1.2,
                WHITE.with_alpha(0.85),
            );
            // A red bar running out under the number.
            let bar_w = (inner.w - box_cut * 2.0) * (left / COUNTDOWN);
            p.rect(
                Rect::new(
                    cx - (inner.w - box_cut * 2.0) / 2.0,
                    inner.bottom() - s * 0.006,
                    bar_w,
                    s * 0.0035,
                ),
                0.0,
                RED,
            );
            solid_text(
                p,
                word("star_auto"),
                cx,
                box_r.y - s * 0.038,
                small,
                WHITE.with_alpha(0.55),
            );
        }
    });

    let bw = s * 0.29;
    let bh = s * 0.09;
    let top = cy + s * 0.11;
    let gap = s * 0.035;
    let answers = [
        (word("star_yes"), "ARGENTWIN", false, cx - gap / 2.0 - bw),
        (word("star_no"), "WINDOWS", true, cx + gap / 2.0),
    ];
    let label_cell = s * 0.0072;
    let cut = s * 0.02;
    for (label, detail, is_no, x) in answers {
        let selected = is_no == no;
        let b = Rect::new(x, top, bw, bh);
        let hit = Rect::new(b.x, b.y, b.w, b.h + s * 0.04);
        let hovered = !going && ui.hovered(hit);
        // Chosen and going in: it flashes.
        let flash = going && selected && ((e * 14.0) as u32).is_multiple_of(2);
        let ink = if is_no { RED } else { WHITE };
        ui.p.faded(shown, |p| {
            if selected {
                p.glow(b, cut, ink.with_alpha(0.6), s * 0.02);
            }
            let rim = if selected {
                (lw * 2.0, ink)
            } else if hovered {
                (lw, WHITE.with_alpha(0.85))
            } else {
                (lw, WHITE.with_alpha(0.5))
            };
            bevelled_box(p, b, cut, BLACK.with_alpha(0.9), rim);
            // A second, broken line inside the top left, as on a HUD.
            let inner = bevelled(b.inset(s * 0.007), cut * 0.75);
            p.polyline(
                &[
                    inner[6],
                    inner[7],
                    inner[0],
                    (inner[0].0 + bw * 0.25, inner[0].1),
                ],
                lw * 0.7,
                WHITE.with_alpha(if selected { 0.5 } else { 0.2 }),
            );
            let sh = s * 0.011;
            let n = 4;
            stripes(
                p,
                b.right() - cut - s * 0.012 - stripes_width(sh, n),
                b.bottom() - s * 0.008 - sh,
                sh,
                n,
                if selected {
                    RED
                } else {
                    WHITE.with_alpha(0.25)
                },
            );
            // The icon: a tick or a cross in a ring.
            let (ix, iy) = (b.x + bh * 0.6, b.y + bh / 2.0);
            let ir = bh * 0.24;
            let icon_ink = if selected { ink } else { WHITE.with_alpha(0.6) };
            ring(p, ix, iy, ir, lw * 1.2, icon_ink);
            if is_no {
                let d = ir * 0.42;
                p.line((ix - d, iy - d), (ix + d, iy + d), lw * 1.3, icon_ink);
                p.line((ix + d, iy - d), (ix - d, iy + d), lw * 1.3, icon_ink);
            } else {
                p.polyline(
                    &[
                        (ix - ir * 0.45, iy),
                        (ix - ir * 0.1, iy + ir * 0.35),
                        (ix + ir * 0.5, iy - ir * 0.35),
                    ],
                    lw * 1.3,
                    icon_ink,
                );
            }
            if !flash {
                let lx = b.x + bw * 0.56;
                let ly = b.y + (bh - label_cell * 7.0) / 2.0;
                if selected {
                    solid_text(
                        p,
                        label,
                        lx + label_cell * 0.5,
                        ly,
                        label_cell,
                        RED.with_alpha(0.55),
                    );
                }
                solid_text(
                    p,
                    label,
                    lx,
                    ly,
                    label_cell,
                    if selected || hovered {
                        WHITE
                    } else {
                        WHITE.with_alpha(0.6)
                    },
                );
            }
            solid_text(
                p,
                detail,
                b.x + bw / 2.0,
                b.bottom() + s * 0.016,
                small,
                WHITE.with_alpha(if selected { 0.8 } else { 0.4 }),
            );
        });
        if !going {
            ui.click(hit, Action::StarChoose(!is_no));
        }
    }
}

/// Powering on: black above and below a line that opens.
fn power_on(ui: &mut Ui, r: Rect, open: f32) {
    if open >= 1.0 {
        return;
    }
    let (_, cy) = r.center();
    let half = r.h / 2.0 * open;
    ui.p.rect(Rect::new(r.x, r.y, r.w, cy - half - r.y), 0.0, BLACK);
    ui.p.rect(
        Rect::new(r.x, cy + half, r.w, r.bottom() - cy - half),
        0.0,
        BLACK,
    );
    ui.p.rect(
        Rect::new(r.x, cy - 1.5, r.w, 3.0),
        0.0,
        WHITE.with_alpha(1.0 - open),
    );
}

// ---- Game Over ---------------------------------------------------------------

fn outro(ui: &mut Ui, r: Rect, t: f32, farewell: Farewell) {
    let headline = farewell.headline();
    let (cx, cy) = r.center();
    let s = r.w.min(r.h);
    let black = ramp(t, 0.0, 0.35);
    ui.p.rect(r, 0.0, Color::rgba(0.0, 0.0, 0.0, black));
    if black < 0.99 {
        return;
    }
    // Interference changes about sixteen times a second.
    let tick = (t * 16.0) as u32;
    let glitching = rnd(tick, 2) > 0.55;
    let size = s * 0.13;
    let text_rect = Rect::new(r.x, cy - size * 0.75, r.w, size * 1.5);
    let style = TextStyle::new(size).weight(900.0).center();
    // The tube switches off after the words.
    let off = ramp(t, 2.55, 2.85);
    let shown = ramp(t, 0.35, 0.65) * (1.0 - off);
    // Flickers while it settles.
    let flicker = if t < 1.0 && rnd(tick, 3) < 0.35 {
        0.25
    } else {
        1.0
    };
    let alpha = shown * flicker;
    if alpha > 0.0 {
        let jump = if glitching {
            (rnd(tick, 1) - 0.5) * s * 0.025
        } else {
            0.0
        };
        let split = s * if glitching { 0.009 } else { 0.004 };
        let at = |dx: f32| text_rect.offset(dx + jump, 0.0);
        ui.p.text(
            headline,
            at(-split),
            style,
            Color::rgba(1.0, 0.1, 0.25, 0.75 * alpha),
        );
        ui.p.text(
            headline,
            at(split),
            style,
            Color::rgba(0.1, 0.9, 1.0, 0.75 * alpha),
        );
        ui.p.text(headline, at(0.0), style, Color::rgba(1.0, 1.0, 1.0, alpha));
        // Slices of the words that jump sideways.
        if glitching {
            for j in 0..3u32 {
                let band_h = size * (0.06 + 0.12 * rnd(tick, 10 + j));
                let band_y = text_rect.y + rnd(tick, 20 + j) * (text_rect.h - band_h);
                let band = Rect::new(r.x, band_y, r.w, band_h);
                let shift = (rnd(tick, 30 + j) - 0.5) * s * 0.08;
                ui.p.clip(band);
                ui.p.rect(band, 0.0, Color::rgba(0.0, 0.0, 0.0, 1.0));
                ui.p.text(
                    headline,
                    text_rect.offset(shift, 0.0),
                    style,
                    Color::rgba(1.0, 1.0, 1.0, alpha),
                );
                ui.p.unclip();
            }
        }
        // What is happening, small, under the words.
        let small = s * 0.022;
        ui.p.text(
            word(farewell.status()),
            Rect::new(r.x, text_rect.bottom() + s * 0.02, r.w, small * 1.6),
            TextStyle::new(small).weight(600.0).center(),
            Color::rgba(1.0, 1.0, 1.0, 0.55 * alpha),
        );
        // Noise.
        for k in 0..36u32 {
            let w = s * (0.004 + 0.03 * rnd(tick * 64 + k, 40));
            let h = s * 0.003;
            ui.p.rect(
                Rect::new(
                    r.x + rnd(tick * 64 + k, 41) * r.w,
                    r.y + rnd(tick * 64 + k, 42) * r.h,
                    w,
                    h,
                ),
                0.0,
                Color::rgba(1.0, 1.0, 1.0, 0.08 + 0.25 * rnd(tick * 64 + k, 43)),
            );
        }
    }
    // Scan lines over everything while the words show.
    if shown > 0.0 {
        let mut y = r.y;
        while y < r.bottom() {
            ui.p.rect(
                Rect::new(r.x, y, r.w, 1.0),
                0.0,
                Color::rgba(0.0, 0.0, 0.0, 0.35 * shown),
            );
            y += 4.0;
        }
    }
    // Switching off: a bright line that narrows to a dot, then black.
    let line_in = ramp(t, 2.55, 2.75);
    if line_in > 0.0 {
        let narrow = ramp(t, 2.8, 3.1);
        let gone = ramp(t, 3.1, 3.3);
        let w = r.w * (1.0 - narrow) + s * 0.01;
        let h = size * (1.0 - line_in) + 3.0;
        let glow = Color::rgba(0.8, 0.95, 1.0, 1.0 - gone);
        let bar = Rect::new(cx - w / 2.0, cy - h / 2.0, w, h);
        ui.p.glow(bar, h / 2.0, glow.with_alpha(0.6 * (1.0 - gone)), s * 0.02);
        ui.p.rect(bar, h / 2.0, glow);
    }
}
