//! The neon frame: a soft light along the edge of the shell's surface
//! (the frame around the windows and every bubble that grows out of it), in
//! the playing song's cover colour, beating with the music. The surface's
//! shader draws it (see `render::blob`); this decides its colour and
//! strength. Off in the settings (Appearance → neon frame), the desktop's
//! menu or `>neon`, in the performance profile, and while nothing plays.

use std::{sync::OnceLock, time::Instant};

use argentwin_config::Config;
use argentwin_theme::Color;

use crate::state::SystemState;

/// The light now: its colour (alpha: strength), the tube's width and how far
/// its glow reaches, in logical pixels. `None` when it is off.
pub struct Light {
    pub colour: Color,
    pub width: f32,
    pub reach: f32,
}

/// The wave's phase starts when the shell starts drawing.
static START: OnceLock<Instant> = OnceLock::new();

pub fn light(config: &Config, state: &SystemState, now: Instant) -> Option<Light> {
    if !config.appearance.neon() {
        return None;
    }
    let playing = state.media.as_ref().is_some_and(|t| t.playing);
    let colour = state.cover_color?;
    if !playing {
        return None;
    }
    let sound = state.spectrum;
    // Subtle at rest; the beats and the loud parts light it up.
    let energy = (sound.level * 0.7 + sound.beat * 0.55).clamp(0.0, 1.0);
    // A slow wave under the beat makes the light feel alive even between
    // hits; its speed, width, reach and beat expansion are configurable.
    let speed = config.appearance.neon_speed.clamp(0.25, 4.0);
    let elapsed = now
        .saturating_duration_since(*START.get_or_init(Instant::now))
        .as_secs_f32();
    let wave = ((elapsed * speed * std::f32::consts::TAU * 0.55).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let pulse = (energy * 0.82 + wave * 0.18).clamp(0.0, 1.0);
    let intensity = config.appearance.neon_intensity.clamp(0.2, 2.0);
    let strength = ((0.2 + 0.68 * pulse) * intensity).clamp(0.0, 1.0);
    let height = config.appearance.neon_height.clamp(0.25, 4.0);
    let expand = config.appearance.neon_expand.clamp(0.0, 3.0);
    let reach = (6.0 + 10.0 * energy * expand) * height;
    let width = 1.6 * config.appearance.neon_width.clamp(0.25, 4.0);
    Some(Light {
        colour: colour.with_alpha(strength),
        width,
        reach,
    })
}
