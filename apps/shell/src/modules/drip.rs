//! The drip style of the music widget: a melting card that drips while a
//! song plays. The drops fall to the bottom of the screen and gather into a
//! see-through liquid that spreads out and slowly fills the desktop, as a
//! jar fills. It only goes away when the user cleans it up (the widget's
//! menu, the desktop's menu or the button floating on the liquid).

use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    fs,
    time::Instant,
};

use norbanner_config::Widget;
use norbanner_core::geom::Rect;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    render::{
        gel,
        paint::{TextStyle, turned_point},
    },
    strings::word,
    ui::Ui,
};

/// How high the liquid can rise, as a share of the screen's height.
pub const MAX_LEVEL: f32 = 0.85;
/// How long cleaning up takes, in seconds.
pub const DRAIN_TIME: f32 = 1.4;
/// The rhythms a drip widget can drip at, slowest first.
pub const RATES: [&str; 3] = ["slow", "normal", "fast"];
/// Below this level the liquid is still a puddle spreading out.
const SPREAD: f32 = 0.02;
/// How fast a drop falls faster, in logical pixels per second².
const GRAVITY: f32 = 2600.0;
/// How long a splash lasts, in seconds.
const SPLASH: f32 = 0.7;

/// The liquid on each screen.
#[derive(Default, Clone, Debug)]
pub struct Liquid {
    /// How full each screen (by number) is, 0 to `MAX_LEVEL`.
    pub levels: HashMap<u32, f32>,
    /// Seconds of dripping so far: it only runs while a song plays, so the
    /// drips hold still while it is paused.
    pub clock: f32,
    /// Screens being cleaned up: the level they started from, and when.
    pub draining: HashMap<u32, (f32, Instant)>,
}

impl Liquid {
    pub fn level(&self, screen: u32) -> f32 {
        self.levels.get(&screen).copied().unwrap_or(0.0)
    }
}

/// Seconds of music it takes to fill a screen at `rate`.
pub fn fill_time(rate: &str) -> f32 {
    match rate {
        "slow" => 5400.0,
        "fast" => 480.0,
        _ => 1800.0,
    }
}

/// Seconds between two drops of one drip at `rate`.
fn period(rate: &str) -> f32 {
    match rate {
        "slow" => 8.0,
        "fast" => 2.6,
        _ => 4.8,
    }
}

fn file() -> std::path::PathBuf {
    norbanner_config::data_dir().join("drip.txt")
}

/// The levels left last time: one `screen level` per line.
pub fn load() -> HashMap<u32, f32> {
    fs::read_to_string(file())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (screen, level) = line.split_once(' ')?;
            let level: f32 = level.trim().parse().ok()?;
            Some((screen.trim().parse().ok()?, level.clamp(0.0, MAX_LEVEL)))
        })
        .collect()
}

pub fn save(levels: &HashMap<u32, f32>) {
    let text: String = levels
        .iter()
        .filter(|(_, level)| **level > 0.0)
        .map(|(screen, level)| format!("{screen} {level}\n"))
        .collect();
    let _ = fs::create_dir_all(norbanner_config::data_dir());
    let _ = fs::write(file(), text);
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

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// One drip hanging from the card.
struct Drip {
    /// How it looks now.
    shape: gel::Drip,
    /// Where its drops leave from, and their radius.
    tip: f32,
    drop: f32,
    /// Seconds since its last drop left.
    since: f32,
}

/// Where each drip hangs: across the card (0–1), the radius of the bulb at
/// its end (share of the card's width) and its longest (share of the
/// widget's height). Uneven, as liquid is.
const SPOTS: [(f32, f32, f32); 4] = [
    (0.2, 0.046, 0.085),
    (0.47, 0.05, 0.15),
    (0.645, 0.033, 0.1),
    (0.795, 0.047, 0.17),
];

/// How much of the card, from its foot up, the drips move.
const FOOT: f32 = 70.0;

/// Share of a drip's cycle spent gathering before its drop lets go.
const RELEASE: f32 = 0.86;

/// The card of a drip widget that fills `r`: the drips hang under it, and
/// its shadow and light need room around.
fn card_of(r: Rect) -> Rect {
    let edge = (r.w * 0.035).clamp(6.0, 16.0);
    Rect::new(r.x + edge, r.y + edge, r.w - edge * 2.0, r.h * 0.79 - edge)
}

fn drips(widget: &Widget, r: Rect, clock: f32) -> Vec<Drip> {
    let card = card_of(r);
    let base = card.bottom();
    SPOTS
        .iter()
        .enumerate()
        .map(|(i, &(across, bulb, longest))| {
            let i = i as u32;
            let p = period(&widget.drip) * (0.75 + 0.5 * rnd(i, 1));
            let u = (clock / p + rnd(i, 2)).fract();
            let bulb = (card.w * bulb).min(r.h * 0.04);
            let long = (r.h * longest).max(bulb * 2.2);
            let short = long * 0.62;
            // Thick liquid: it stretches slowly, faster as its weight
            // wins, lets go, then springs back with a small wobble.
            let (grow, full) = if u < RELEASE {
                let v = u / RELEASE;
                (v.powf(2.2), smooth(v))
            } else {
                let v = (u - RELEASE) / (1.0 - RELEASE);
                (
                    (1.0 - smooth(v * 1.4)) + 0.12 * (v * 3.0 * PI).sin() * (1.0 - v),
                    0.0,
                )
            };
            // The bulb fills, the neck thins; the drop takes what it had.
            let radius = bulb * (0.8 + 0.2 * full);
            let len = short + (long - short) * grow;
            Drip {
                shape: gel::Drip {
                    x: card.x + card.w * across,
                    y: base + len - radius,
                    bulb: radius,
                    neck: bulb * (0.72 - 0.22 * grow.clamp(0.0, 1.0)),
                },
                tip: base + long - bulb * 0.4,
                drop: (bulb * 0.5).clamp(2.5, 9.0),
                since: if u >= RELEASE {
                    u - RELEASE
                } else {
                    u + (1.0 - RELEASE)
                } * p,
            }
        })
        .collect()
}

/// How far a drop has fallen after `since` seconds, and how fast it goes:
/// it clings for a moment before it lets go.
fn fall(since: f32) -> (f32, f32) {
    const CLING: f32 = 0.16;
    let slow = since.min(CLING);
    let free = since - slow;
    let creep = 60.0;
    (
        creep * slow + creep * free + 0.5 * GRAVITY * free * free,
        creep + GRAVITY * free,
    )
}

fn stretch(speed: f32) -> f32 {
    (speed / 2600.0).min(0.9)
}

/// The liquid's colour: `main` as deep, clean glass.
fn tone(main: Color) -> Color {
    let top = main.r.max(main.g).max(main.b).max(0.01);
    let low = main.r.min(main.g).min(main.b);
    // A pale colour would be milk: what they all share mostly goes.
    let clean = |v: f32| ((v - low * 0.6) / (top - low * 0.6).max(0.05)).clamp(0.0, 1.0) * 0.95;
    Color::rgba(clean(main.r), clean(main.g), clean(main.b), 1.0)
}

/// The melting card of a drip widget, the song's cover inside the glass.
/// Returns the card, where the player goes.
pub fn body(ui: &mut Ui, widget: &Widget, r: Rect, main: Color, cover: Option<u64>) -> Rect {
    let clock = ui.state.drip.clock;
    let card = card_of(r);
    let hanging = drips(widget, r, clock);
    let playing = ui.state.media.as_ref().is_some_and(|t| t.playing);
    let drops = hanging
        .iter()
        .filter(|_| playing)
        .filter_map(|d| {
            let (fallen, speed) = fall(d.since);
            let y = d.tip + fallen;
            inside(r, y, d.drop, speed).then(|| gel::Drop {
                x: d.shape.x,
                y,
                radius: d.drop,
                stretch: stretch(speed),
            })
        })
        .collect();
    let gel = gel::Gel {
        card: Some(card),
        radius: card.w * 0.11,
        bevel: (card.w * 0.045).clamp(8.0, 18.0),
        color: tone(main),
        clock,
        shadow: card.x - r.x + 4.0,
        drips: hanging.iter().map(|d| d.shape).collect(),
        drops,
    };
    let art = ui.state.media.as_ref().and_then(|t| t.artwork.clone());
    let cover = cover.zip(art.as_deref());
    let plain = Color::rgba(0.05, 0.04, 0.08, 0.95);
    if !gel::ready() {
        ui.p.rect(card, gel.radius, plain);
        return card;
    }
    // Only its foot and the drips move: the rest is drawn once and kept.
    let cut = (card.bottom() - FOOT).max(r.y);
    let upper = ui.p.whole_pixels(Rect::new(r.x, r.y, r.w, cut - r.y));
    let lower = Rect::new(r.x, upper.bottom(), r.w, r.bottom() - upper.bottom());
    let still = gel::Gel {
        clock: 0.0,
        drips: Vec::new(),
        drops: Vec::new(),
        ..gel.clone()
    };
    let key = ui.p.keep_key((
        "drip",
        cover.map(|(key, _)| key),
        [r.x, r.y, r.w, r.h, main.r, main.g, main.b].map(f32::to_bits),
    ));
    if !ui.p.draw_kept(key, upper) {
        match ui.p.begin_keep(key, upper) {
            Some(keep) => {
                ui.p.gel(&still, cover, upper);
                ui.p.end_keep(keep);
                ui.p.draw_kept(key, upper);
            }
            // It cannot be kept here (inside a clip).
            None => {
                ui.p.gel(&still, cover, upper);
            }
        }
    }
    if !ui.p.gel(&gel, cover, lower) {
        ui.p.rect(card, gel.radius, plain);
    }
    card
}

/// Whether a drop at `y` is still the widget's to draw: past its end it is
/// the desktop's.
fn inside(r: Rect, y: f32, radius: f32, speed: f32) -> bool {
    y + radius * (2.0 + stretch(speed)) < r.bottom()
}

/// The liquid at the bottom of a screen and the drops falling into it,
/// under the widgets. `sources` are this screen's drip widgets.
pub fn pool(ui: &mut Ui, bounds: Rect, screen: u32, sources: &[(Rect, &Widget)]) {
    let level = ui.state.drip.level(screen);
    let clock = ui.state.drip.clock;
    let main = ui.state.cover_color.unwrap_or(ui.pal.primary);
    let glass = tone(main);
    let white = |a: f32| Color::rgba(1.0, 1.0, 1.0, a);
    let playing = ui.state.media.as_ref().is_some_and(|t| t.playing);

    // It spreads out from under the first drip widget until it covers the
    // whole bottom, then rises.
    let centre = sources
        .first()
        .map_or(bounds.center().0, |(r, _)| r.center().0);
    let far = (centre - bounds.x).max(bounds.right() - centre);
    let half = (level / SPREAD).sqrt().min(1.0) * (far * 1.6 + 40.0);
    let depth = level * bounds.h;
    let edge = |x: f32| smooth((half - (x - centre).abs()) / (half * 0.35 + 10.0));
    let still = |x: f32| bounds.bottom() - depth * edge(x);

    // The drops: falling, or splashing where they hit.
    let mut falling = Vec::new();
    let mut hits: Vec<(f32, f32)> = Vec::new();
    if playing {
        for (r, widget) in sources {
            for d in drips(widget, *r, clock) {
                // A widget turned in depth lets go where it is seen to.
                let (x, tip) = turned_point(*r, widget.tilt, widget.tilt_y, (d.shape.x, d.tip));
                let floor = still(x);
                if tip >= floor - 2.0 {
                    continue;
                }
                let (fallen, speed) = fall(d.since);
                if tip + fallen < floor - d.drop {
                    if !inside(*r, d.tip + fallen, d.drop, speed) {
                        falling.push(gel::Drop {
                            x,
                            y: tip + fallen,
                            radius: d.drop,
                            stretch: stretch(speed),
                        });
                    }
                } else {
                    let age = d.since - landing(floor - tip);
                    if (0.0..SPLASH).contains(&age) {
                        hits.push((x, age));
                    }
                }
            }
        }
    }

    if level > 0.0005 {
        // The surface: two slow waves, and rings where drops land.
        let swell = (depth * 0.25).min(5.0);
        let surface = |x: f32| {
            let mut y = swell
                * (0.6 * (x * 0.011 + clock * 1.4).sin() + 0.4 * (x * 0.023 - clock * 2.1).sin());
            for &(at, age) in &hits {
                let d = (x - at).abs();
                if d < age * 320.0 {
                    y += 5.0
                        * (-age * 3.0).exp()
                        * (d * 0.07 - age * 14.0).sin()
                        * (-d / 140.0).exp();
                }
            }
            (still(x) + y * edge(x)).min(bounds.bottom())
        };
        let mut top = Vec::new();
        let mut x = bounds.x - 4.0;
        while x <= bounds.right() + 4.0 {
            top.push((x, surface(x)));
            x += 5.0;
        }
        let mut shape = top.clone();
        shape.push((bounds.right() + 4.0, bounds.bottom() + 4.0));
        shape.push((bounds.x - 4.0, bounds.bottom() + 4.0));
        ui.p.shape(
            &shape,
            Color::rgba(glass.r * 0.5, glass.g * 0.5, glass.b * 0.5, 0.5),
            Color::rgba(glass.r * 0.12, glass.g * 0.12, glass.b * 0.12, 0.78),
            None,
        );
        // Light on the surface, only where there is liquid.
        let lit: Vec<(f32, f32)> = top.iter().copied().filter(|p| edge(p.0) > 0.02).collect();
        ui.p.polyline(&lit, 9.0, glass.with_alpha(0.2));
        ui.p.polyline(&lit, 4.0, glass.with_alpha(0.35));
        ui.p.polyline(&lit, 1.4, white(0.7));
        // Bubbles rising through it.
        if depth > 30.0 {
            for i in 0..12u32 {
                let x = bounds.x + rnd(i, 20) * bounds.w;
                if edge(x) < 0.5 {
                    continue;
                }
                let period = 4.0 + rnd(i, 21) * 4.0;
                let k = (clock / period + rnd(i, 22)).fract();
                let y = bounds.bottom() - k * depth * 0.95;
                let wobble = (clock * 3.0 + i as f32).sin() * 3.0;
                let radius = 2.0 + rnd(i, 23) * 4.0;
                if y > surface(x) + radius {
                    ui.p.arc(x + wobble, y, radius, 0.0, TAU, 1.2, white(0.3));
                }
            }
        }
        // Cleaning it up, by hand.
        if level > 0.003 && !ui.state.drip.draining.contains_key(&screen) {
            let t = *ui.t;
            let label = word("drip_clean_short");
            let style = TextStyle::new(t.font.small).weight(650.0);
            let (tw, _) = ui.p.measure(label, style);
            let h = 34.0;
            let w = tw + h + 24.0;
            let x = bounds.right() - w - 28.0;
            let y =
                (surface(x + w / 2.0) - h - 14.0).clamp(bounds.y + 60.0, bounds.bottom() - h - 8.0);
            let button = Rect::new(x, y, w, h);
            let hovered = ui.hovered(button);
            ui.p.rect(
                button,
                h / 2.0,
                ui.pal.surface.with_alpha(if hovered { 0.85 } else { 0.6 }),
            );
            ui.p.outline(
                button,
                h / 2.0,
                1.0,
                white(if hovered { 0.5 } else { 0.25 }),
            );
            ui.p.icon(
                icons::CLEANING_SERVICES,
                button.x + h * 0.6,
                button.y + h / 2.0,
                h * 0.5,
                1.0,
                main,
            );
            ui.p.text(
                label,
                Rect::new(button.x + h, button.y, tw + 12.0, h),
                style,
                ui.pal.on_surface,
            );
            ui.click(button, Action::CleanDrip(screen));
        }
    }

    // Splashes: a few droplets thrown up where each drop landed.
    for &(at, age) in &hits {
        let fade = 1.0 - age / SPLASH;
        let floor = still(at);
        for j in 0..4u32 {
            let seed = (at as u32).wrapping_add(j * 7);
            let vx = (rnd(seed, 30) - 0.5) * 160.0;
            let vy = -(140.0 + rnd(seed, 31) * 140.0);
            let x = at + vx * age;
            let y = floor + vy * age + 0.5 * GRAVITY * age * age;
            if y < floor + 2.0 {
                ui.p.circle(x, y, 2.0 + rnd(seed, 32) * 1.5, main.with_alpha(0.6 * fade));
            }
        }
    }
    for drop in falling {
        let reach = drop.radius * 4.0 + 10.0;
        let within = Rect::new(drop.x - reach, drop.y - reach, reach * 2.0, reach * 2.0);
        ui.p.gel(
            &gel::Gel {
                color: tone(main),
                clock,
                shadow: 6.0,
                drops: vec![drop],
                ..Default::default()
            },
            None,
            within,
        );
    }
}

/// Seconds a drop takes to fall `height`.
fn landing(height: f32) -> f32 {
    // `fall` only grows: halve the time between too early and too late.
    let (mut early, mut late) = (0.0, 4.0);
    for _ in 0..20 {
        let middle = (early + late) / 2.0;
        if fall(middle).0 < height {
            early = middle;
        } else {
            late = middle;
        }
    }
    late
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_lands_when_it_has_fallen_that_far() {
        for height in [4.0, 60.0, 900.0] {
            assert!((fall(landing(height)).0 - height).abs() < 0.5);
        }
    }

    /// The drips and the drops they gather stay inside the widget.
    #[test]
    fn the_drips_hang_inside_the_widget() {
        let widget = Widget::default();
        for (w, h) in [(240.0, 380.0), (300.0, 540.0), (600.0, 500.0)] {
            let r = Rect::new(100.0, 50.0, w, h);
            let card = card_of(r);
            for step in 0..200 {
                for d in drips(&widget, r, step as f32 * 0.1) {
                    let s = d.shape;
                    assert!(s.y + s.bulb * 1.12 < r.bottom(), "{w}x{h}: {s:?}");
                    assert!(s.y > card.bottom() - s.bulb, "{w}x{h}: {s:?}");
                    assert!(s.x - s.bulb > card.x && s.x + s.bulb < card.right());
                }
            }
        }
    }
}
