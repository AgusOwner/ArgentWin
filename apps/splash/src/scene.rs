//! The picture: the dragon glowing red over a dark grid of dots, a trail of
//! light running behind it, the name, and the progress along the foot. Drawn
//! by the processor, pixel by pixel: it is small, and an installer cannot
//! count on a graphics card.

/// The window's size, in logical pixels.
pub const WIDTH: f32 = 560.0;
pub const HEIGHT: f32 = 320.0;
/// The dragon's square and the name's box: left, top, width, height.
pub const LOGO: [f32; 4] = [36.0, 46.0, 212.0, 212.0];
pub const NAME: [f32; 4] = [270.0, 133.0, 250.0, 56.0];

const BAR: f32 = 8.0;
const ROUNDING: f32 = 14.0;
/// The light's red, and what it turns to where it is strongest.
const RED: [f32; 3] = [1.0, 0.09, 0.07];
const HOT: [f32; 3] = [1.0, 0.72, 0.62];

/// Premultiplied BGRA pixels, 0 to 1.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
}

impl Picture {
    pub fn from_bgra(width: usize, height: usize, bytes: &[u8]) -> Self {
        let pixels = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p.map(|c| f32::from(c) / 255.0))
            .collect();
        Self {
            width,
            height,
            pixels,
        }
    }

    fn at(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x >= self.width as isize || y >= self.height as isize {
            return [0.0; 4];
        }
        self.pixels[y as usize * self.width + x as usize]
    }
}

pub struct Scene {
    pub width: usize,
    pub height: usize,
    scale: f32,
    logo: Picture,
    name: Picture,
    /// The background, which never changes: red, green, blue.
    ground: Vec<[f32; 3]>,
    /// How strongly the dragon's light reaches each pixel.
    glow: Vec<f32>,
    /// How much of each pixel is inside the rounded window.
    inside: Vec<f32>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn bump(x: f32, wide: f32) -> f32 {
    (-(x / wide).powi(2)).exp()
}

/// Where the trail runs, in logical pixels: from the lower left, up behind
/// the dragon and away over the name.
fn trail(x: f32) -> f32 {
    72.0 + 186.0 / (1.0 + ((x - 212.0) / 52.0).exp()) - 0.035 * (x - 280.0)
}

/// A blur that leaves nearly a bell curve: three passes of an average.
fn blur(field: &mut [f32], width: usize, height: usize, radius: usize) {
    let mut other = vec![0.0; field.len()];
    let over = 1.0 / (2 * radius + 1) as f32;
    let run = |from: &[f32], to: &mut [f32], start: usize, step: usize, count: usize| {
        let get = |n: isize| {
            if n < 0 || n >= count as isize {
                0.0
            } else {
                from[start + n as usize * step]
            }
        };
        let r = radius as isize;
        let mut sum: f32 = (-r..=r).map(get).sum();
        for n in 0..count as isize {
            to[start + n as usize * step] = sum * over;
            sum += get(n + r + 1) - get(n - r);
        }
    };
    for _ in 0..3 {
        for y in 0..height {
            run(field, &mut other, y * width, 1, width);
        }
        for x in 0..width {
            run(&other, field, x, width, height);
        }
    }
}

/// A number from 0 to 1 that depends only on `n`.
fn chance(n: u32) -> f32 {
    let n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    let n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

impl Scene {
    /// `logo` and `name` come at the size they are drawn.
    pub fn new(scale: f32, logo: Picture, name: Picture) -> Self {
        let width = (WIDTH * scale).round() as usize;
        let height = (HEIGHT * scale).round() as usize;
        let size = width * height;
        let (left, top) = (
            (LOGO[0] * scale).round() as isize,
            (LOGO[1] * scale).round() as isize,
        );
        // The dragon's own shape, blurred near and far.
        let shape: Vec<f32> = (0..size)
            .map(|i| logo.at((i % width) as isize - left, (i / width) as isize - top)[3])
            .collect();
        let mut near = shape.clone();
        blur(&mut near, width, height, (5.0 * scale) as usize);
        let mut far = shape;
        blur(&mut far, width, height, (22.0 * scale) as usize);
        let glow = near
            .iter()
            .zip(&far)
            .map(|(near, far)| near * 0.5 + far * 1.05)
            .collect();
        let middle = [LOGO[0] + LOGO[2] / 2.0, LOGO[1] + LOGO[3] / 2.0];
        let mut ground = Vec::with_capacity(size);
        let mut inside = Vec::with_capacity(size);
        for y in 0..height {
            for x in 0..width {
                let (lx, ly) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                let away = (lx - middle[0]).hypot(ly - middle[1]);
                let warm = bump(away, 190.0);
                // A dot every 20 pixels, clearer near the light.
                let step = |v: f32| (v / 20.0 - (v / 20.0).round()) * 20.0;
                let dot = smooth(1.3, 0.5, step(lx).hypot(step(ly))) * (0.05 + 0.13 * warm);
                ground.push([
                    0.022 + 0.075 * warm + dot,
                    0.020 + 0.004 * warm + dot * 0.8,
                    0.024 + 0.006 * warm + dot * 0.8,
                ]);
                let corner = |v: f32, long: f32| (ROUNDING - v.min(long - v)).max(0.0);
                let out = corner(lx, WIDTH).hypot(corner(ly, HEIGHT)) - ROUNDING;
                inside.push((0.5 - out * scale).clamp(0.0, 1.0));
            }
        }
        Self {
            width,
            height,
            scale,
            logo,
            name,
            ground,
            glow,
            inside,
        }
    }

    /// Draws the moment `t` (seconds since it opened) with this much
    /// progress, into premultiplied BGRA. `shown` fades the whole window.
    pub fn draw(&self, t: f32, progress: f32, shown: f32, out: &mut [u8]) {
        let s = self.scale;
        let logo_at = [
            (LOGO[0] * s).round() as isize,
            (LOGO[1] * s).round() as isize,
        ];
        let name_at = [
            (NAME[0] * s).round() as isize,
            (NAME[1] * s).round() as isize,
        ];
        // The light wakes with a flash, then breathes.
        let wake = smooth(0.1, 0.75, t);
        let flash = if t > 0.6 {
            ((0.6 - t) * 3.2).exp()
        } else {
            smooth(0.3, 0.6, t)
        };
        let light = wake * (0.78 + 0.12 * (t * 2.4).sin()) + 0.75 * flash;
        let logo_in = smooth(0.0, 0.4, t);
        // The trail is drawn from the left; then pulses run along it.
        let head = -40.0 + 680.0 * smooth(0.15, 1.15, t);
        let columns: Vec<(f32, f32, f32)> = (0..self.width)
            .map(|x| {
                let lx = (x as f32 + 0.5) / s;
                let slope = trail(lx + 0.5) - trail(lx - 0.5);
                let pulses: f32 = [0.0, 0.43]
                    .iter()
                    .map(|k| {
                        let at = -90.0 + 740.0 * ((t - 0.9) * 0.55 + k).rem_euclid(1.0);
                        let gone = lx - at;
                        // A sharp head with a long tail behind it.
                        bump(gone, if gone > 0.0 { 9.0 } else { 62.0 })
                    })
                    .sum();
                let bright = smooth(12.0, -12.0, lx - head) * (0.42 + pulses * smooth(0.9, 1.3, t))
                    + 1.5 * bump(lx - head, 26.0);
                (trail(lx), (1.0 + slope * slope).sqrt().recip(), bright)
            })
            .collect();
        let shine = -80.0 + 460.0 * ((t - 1.0) / 2.6).rem_euclid(1.0);
        let name_in = NAME[0] - 20.0 + (NAME[2] + 60.0) * smooth(0.5, 1.15, t);
        let done = progress.clamp(0.0, 1.0) * WIDTH;
        let sparks = self.sparks(t);

        let line_of = |y: usize, row: &mut [u8]| {
            let ly = (y as f32 + 0.5) / s;
            for x in 0..self.width {
                let i = y * self.width + x;
                let lx = (x as f32 + 0.5) / s;
                let mut c = self.ground[i];
                let (line, lean, bright) = columns[x];
                let off = (ly - line).abs() * lean;
                let mut red = self.glow[i] * light;
                let mut hot = self.glow[i].powi(2) * light * 0.22;
                if off < 60.0 {
                    red += bright * (0.55 * bump(off, 3.6) + 0.2 * bump(off, 17.0));
                    hot += bright * 1.15 * bump(off, 1.0);
                }
                for k in 0..3 {
                    c[k] += RED[k] * red + HOT[k] * hot;
                }
                // The dragon, with a gleam that crosses it now and then.
                let l = self
                    .logo
                    .at(x as isize - logo_at[0], y as isize - logo_at[1]);
                if l[3] > 0.0 {
                    let gleam = 0.35 * bump(lx + ly * 0.45 - 60.0 - shine, 16.0) * wake;
                    let lit = 0.97 + gleam;
                    for (k, from) in [(0, 2), (1, 1), (2, 0)] {
                        let own = l[from] * lit;
                        c[k] = c[k] * (1.0 - l[3] * logo_in) + own * logo_in;
                    }
                }
                // The name appears from the left, hot at the edge.
                let n = self
                    .name
                    .at(x as isize - name_at[0], y as isize - name_at[1])[3];
                if n > 0.0 {
                    let a = n * smooth(18.0, -6.0, lx - name_in);
                    let edge = bump(lx - name_in, 22.0) * smooth(1.25, 0.9, t);
                    for k in 0..3 {
                        let ink = [0.96, 0.95, 0.95][k];
                        c[k] = c[k] * (1.0 - a) + a * (ink * (1.0 - edge) + HOT[k] * edge);
                    }
                }
                // The progress, along the whole foot.
                let into = ly - (HEIGHT - BAR);
                if into > -10.0 {
                    let on = smooth(0.5, -0.5, (lx - done) * s);
                    let bar = smooth(-0.5, 0.5, into * s);
                    let wave = bump((lx / WIDTH - t * 0.7).rem_euclid(1.0) - 0.5, 0.12);
                    let tip = bump(lx - done, 26.0) * smooth(0.0, 0.02, progress);
                    for k in 0..3 {
                        let fill =
                            RED[k] * (0.82 + 0.1 * wave) + HOT[k] * (0.1 * wave + 0.55 * tip * on);
                        let track = 0.07;
                        c[k] = c[k] * (1.0 - bar) + bar * (track + (fill - track) * on);
                        // It lights what is just above it.
                        c[k] += (1.0 - bar) * RED[k] * on * 0.16 * bump(into, 6.0);
                    }
                }
                self.put(&mut row[x * 4..x * 4 + 4], i, c, shown);
            }
        };
        // A few processors share the rows.
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        let rows = self.height.div_ceil(hands);
        std::thread::scope(|scope| {
            for (n, part) in out.chunks_mut(rows * self.width * 4).enumerate() {
                let line_of = &line_of;
                scope.spawn(move || {
                    for (y, row) in part.chunks_mut(self.width * 4).enumerate() {
                        line_of(n * rows + y, row);
                    }
                });
            }
        });
        for (px, py, size, bright) in sparks {
            self.splat(out, px, py, size, bright * shown);
        }
    }

    fn put(&self, pixel: &mut [u8], i: usize, c: [f32; 3], shown: f32) {
        let a = self.inside[i] * shown;
        // Strong light goes softly to white instead of clipping.
        let soft = |v: f32| {
            if v < 0.85 {
                v
            } else {
                1.0 - 0.15 * (-(v - 0.85) / 0.15).exp()
            }
        };
        let byte = |v: f32| (v * a * 255.0 + 0.5) as u8;
        pixel.copy_from_slice(&[
            byte(soft(c[2])),
            byte(soft(c[1])),
            byte(soft(c[0])),
            byte(1.0),
        ]);
    }

    /// Sparks that leave the trail and rise: where, how large, how bright.
    fn sparks(&self, t: f32) -> Vec<(f32, f32, f32, f32)> {
        (0..26u32)
            .filter_map(|n| {
                let life = 1.1 + 1.3 * chance(n * 7 + 1);
                let turn = (t - 0.5) / life + chance(n * 7 + 2);
                let (round, age) = (turn.floor(), turn.fract());
                if t < 0.5 {
                    return None;
                }
                let seed = n * 977 + round as u32 * 131;
                let x = 30.0 + 500.0 * chance(seed) + 26.0 * age;
                let y = trail(x) + 8.0 * (chance(seed + 3) - 0.5)
                    - (14.0 + 34.0 * chance(seed + 5)) * age;
                let bright = smooth(0.0, 0.15, age) * (1.0 - age).powi(2);
                Some((x, y, 0.7 + 0.8 * chance(seed + 9), bright * 0.9))
            })
            .collect()
    }

    /// Adds a soft point of light.
    fn splat(&self, out: &mut [u8], x: f32, y: f32, size: f32, bright: f32) {
        let s = self.scale;
        let reach = (size * 3.0 * s).ceil() as isize;
        let (cx, cy) = (x * s, y * s);
        for py in cy as isize - reach..=cy as isize + reach {
            for px in cx as isize - reach..=cx as isize + reach {
                if px < 0 || py < 0 || px >= self.width as isize || py >= self.height as isize {
                    continue;
                }
                let i = py as usize * self.width + px as usize;
                let off = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) / s;
                let more = bump(off, size) * bright * self.inside[i];
                for (k, from) in [(0, 2), (1, 1), (2, 0)] {
                    let was = f32::from(out[i * 4 + k]);
                    // Never above the pixel's own opacity.
                    let most = f32::from(out[i * 4 + 3]);
                    out[i * 4 + k] = (was + HOT[from] * more * 255.0).min(most) as u8;
                }
            }
        }
    }
}

/// How full the bar looks: it follows the installer, never goes back, and
/// creeps on through the steps that take long without saying so.
#[derive(Default)]
pub struct Progress {
    pub shown: f32,
}

impl Progress {
    pub fn step(&mut self, real: f32, done: bool, t: f32, dt: f32) {
        let target = if done {
            1.0
        } else {
            (real * 0.94).max(0.88 * (1.0 - (-t / 7.0).exp()))
        };
        let pace = if done { 11.0 } else { 5.0 };
        self.shown += (target - self.shown).max(0.0) * (1.0 - (-dt * pace).exp());
        if done && self.shown > 0.996 {
            self.shown = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(width: usize, height: usize) -> Picture {
        Picture::from_bgra(width, height, &vec![255; width * height * 4])
    }

    fn scene(scale: f32) -> Scene {
        let size = |v: f32| (v * scale) as usize;
        Scene::new(
            scale,
            block(size(LOGO[2]), size(LOGO[3])),
            block(size(NAME[2]), size(NAME[3])),
        )
    }

    #[test]
    fn the_bar_only_goes_forward_and_ends_full() {
        let mut bar = Progress::default();
        let mut last = 0.0;
        for n in 0..240 {
            let t = n as f32 / 60.0;
            // It says half, then forgets, as a new page of the installer does.
            bar.step(if n < 60 { 0.5 } else { 0.0 }, n > 180, t, 1.0 / 60.0);
            assert!(bar.shown >= last && bar.shown <= 1.0);
            assert!(n > 180 || bar.shown < 0.95);
            last = bar.shown;
        }
        assert_eq!(last, 1.0);
    }

    #[test]
    fn colours_never_pass_their_opacity() {
        for scale in [1.0, 1.5] {
            let scene = scene(scale);
            let mut out = vec![0; scene.width * scene.height * 4];
            for t in [0.0, 0.6, 1.4, 3.0] {
                scene.draw(t, 0.5, 0.6, &mut out);
                let fine = |p: &[u8; 4]| p[..3].iter().all(|c| *c <= p[3]);
                assert!(out.as_chunks::<4>().0.iter().all(fine));
            }
            // The corners are cut round.
            assert_eq!(out[3], 0);
        }
    }

    #[test]
    fn the_bar_shows_how_far_it_is() {
        let scene = scene(1.0);
        let mut out = vec![0; scene.width * scene.height * 4];
        scene.draw(2.0, 0.5, 1.0, &mut out);
        let red = |x: usize| out[((HEIGHT as usize - 4) * scene.width + x) * 4 + 2];
        assert!(red(140) > 180 && red(420) < 60);
    }
}
