//! The drip style of the music widget: a melting card of liquid glass that
//! drips while a song plays. Its drops thin out and are gone before they
//! leave the widget, so only its own place is drawn again.

use std::f32::consts::PI;

use norbanner_config::Widget;
use norbanner_core::geom::Rect;
use norbanner_theme::Color;

use crate::{render::gel, ui::Ui};

/// The rhythms a drip widget can drip at, slowest first.
pub const RATES: [&str; 3] = ["slow", "normal", "fast"];
/// How fast a drop falls faster, in logical pixels per second².
const GRAVITY: f32 = 2600.0;
/// How far the drips have come.
#[derive(Default, Clone, Debug)]
pub struct Liquid {
    /// Seconds of dripping so far: it only runs while a song plays, so the
    /// drips hold still while it is paused.
    pub clock: f32,
}

/// Seconds between two drops of one drip at `rate`.
fn period(rate: &str) -> f32 {
    match rate {
        "slow" => 8.0,
        "fast" => 2.6,
        _ => 4.8,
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
            let radius = d.drop * left(r, d.tip, y);
            (radius > 0.6).then(|| gel::Drop {
                x: d.shape.x,
                y,
                radius,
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

/// What is left of a drop that let go at `tip` and is at `y`, 0 to 1: it
/// thins out on its way and is gone at the widget's foot.
fn left(r: Rect, tip: f32, y: f32) -> f32 {
    let end = r.bottom() - 4.0;
    smooth((end - y) / ((end - tip) * 0.7).max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is drawn outside the widget: only its place is wiped.
    #[test]
    fn a_drop_is_gone_at_the_widgets_foot() {
        for (w, h) in [(240.0, 380.0), (300.0, 540.0), (600.0, 500.0)] {
            let r = Rect::new(100.0, 50.0, w, h);
            for d in drips(&Widget::default(), r, 0.0) {
                assert!(left(r, d.tip, d.tip) > 0.99);
                for step in 0..200 {
                    let (fallen, speed) = fall(step as f32 * 0.005);
                    let y = d.tip + fallen;
                    let radius = d.drop * left(r, d.tip, y);
                    if radius > 0.6 {
                        let foot = y + radius * (1.0 + stretch(speed));
                        assert!(foot < r.bottom(), "{w}x{h}: {foot}");
                    }
                }
            }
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
