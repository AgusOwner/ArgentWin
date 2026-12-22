//! What stands out in a picture (a person, an animal, a building), cut out
//! of it, so something can be drawn behind it: the depth clock.
//!
//! A small neural network (U²-Net's light version, `assets/models`) runs on
//! this computer. It takes a couple of seconds, once for each wallpaper.

mod net;

use crate::icons::IconImage;

static MODEL: &[u8] = include_bytes!("../../../../assets/models/u2netp.onnx");

/// The network sees pictures of this side.
const SIDE: usize = 320;

/// Where a picture's subject is. Only the network's small mask is kept: the
/// cut out picture is as large as the screen, and made when it is needed.
#[derive(Clone, Debug)]
pub struct Subject {
    pub width: u32,
    pub height: u32,
    /// `SIDE`×`SIDE`: 255 on the subject, 0 off it.
    mask: Vec<u8>,
}

impl Subject {
    /// The subject of `image`. `None` when nothing stands out, or nearly
    /// everything does: there would be no depth to show.
    #[must_use]
    pub fn find(image: &IconImage) -> Option<Self> {
        let (w, h) = (image.width as usize, image.height as usize);
        if w < 2 || h < 2 || image.bgra.len() < w * h * 4 {
            return None;
        }
        let Some(mask) = net::run(MODEL, shrink(image), SIDE) else {
            crate::log::line("could not look for the wallpaper's subject");
            return None;
        };
        Some(Self {
            width: image.width,
            height: image.height,
            mask: stretch(&mask)?
                .iter()
                .map(|v| (v * 255.0).round() as u8)
                .collect(),
        })
    }

    /// `image`, the one it was found in, with everything but the subject
    /// see-through (premultiplied).
    #[must_use]
    pub fn cut_out(&self, image: &IconImage) -> Option<IconImage> {
        let (w, h) = (self.width as usize, self.height as usize);
        if (image.width, image.height) != (self.width, self.height) || image.bgra.len() < w * h * 4
        {
            return None;
        }
        let columns: Vec<_> = (0..w).map(|x| place(x, w)).collect();
        let mut bgra = vec![0; w * h * 4];
        for (y, (to, from)) in bgra
            .chunks_exact_mut(w * 4)
            .zip(image.bgra.chunks_exact(w * 4))
            .enumerate()
        {
            let (y0, y1, fy) = place(y, h);
            let (a, b) = (&self.mask[y0 * SIDE..], &self.mask[y1 * SIDE..]);
            for ((to, from), &(x0, x1, fx)) in to
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(from.as_chunks::<4>().0)
                .zip(&columns)
            {
                let corners = [a[x0], a[x1], b[x0], b[x1]];
                if corners == [0; 4] {
                    continue;
                }
                let k = between(corners, fx, fy) / 255.0;
                for (to, from) in to.iter_mut().zip(from) {
                    *to = (f32::from(*from) * k).round() as u8;
                }
            }
        }
        Some(IconImage {
            width: self.width,
            height: self.height,
            bgra,
        })
    }

    /// Whether the subject is at pixel `(x, y)` of the picture.
    #[must_use]
    pub fn is_at(&self, x: usize, y: usize) -> bool {
        let (w, h) = (self.width as usize, self.height as usize);
        x < w && y < h && at(&self.mask, x, y, w, h) > 96.0
    }

    /// One from its mask at `(x, y)`, both from 0 to 1 (for tests).
    #[must_use]
    pub fn from_shape(width: u32, height: u32, inside: impl Fn(f32, f32) -> bool) -> Self {
        let along = |n: usize| (n as f32 + 0.5) / SIDE as f32;
        Self {
            width,
            height,
            mask: (0..SIDE * SIDE)
                .map(|n| u8::from(inside(along(n % SIDE), along(n / SIDE))) * 255)
                .collect(),
        }
    }
}

/// The picture at the network's size, as it was taught to see them: each
/// colour on its own plane, red first, centred on the usual photograph's.
fn shrink(image: &IconImage) -> Vec<f32> {
    let (w, h) = (image.width as usize, image.height as usize);
    let mut out = vec![0.0; SIDE * SIDE * 3];
    let mut brightest = 1.0_f32;
    for y in 0..SIDE {
        let rows = y * h / SIDE..((y + 1) * h / SIDE).max(y * h / SIDE + 1);
        for x in 0..SIDE {
            let columns = x * w / SIDE..((x + 1) * w / SIDE).max(x * w / SIDE + 1);
            let count = (rows.len() * columns.len()) as f32;
            let mut sum = [0.0_f32; 3];
            for row in rows.clone() {
                for column in columns.clone() {
                    let px = &image.bgra[(row * w + column) * 4..][..3];
                    for (s, c) in sum.iter_mut().zip(px.iter().rev()) {
                        *s += f32::from(*c);
                    }
                }
            }
            for (plane, s) in sum.iter().enumerate() {
                let v = s / count;
                brightest = brightest.max(v);
                out[plane * SIDE * SIDE + y * SIDE + x] = v;
            }
        }
    }
    for (plane, (mean, spread)) in [(0.485, 0.229), (0.456, 0.224), (0.406, 0.225)]
        .into_iter()
        .enumerate()
    {
        for v in &mut out[plane * SIDE * SIDE..][..SIDE * SIDE] {
            *v = (*v / brightest - mean) / spread;
        }
    }
    out
}

/// The mask from 0 to 1 with firmer edges, if there is a subject in it.
fn stretch(mask: &[f32]) -> Option<Vec<f32>> {
    if mask.len() < SIDE * SIDE {
        return None;
    }
    let mask = &mask[..SIDE * SIDE];
    let low = mask.iter().copied().fold(f32::INFINITY, f32::min);
    let high = mask.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    // Nowhere is it sure of a subject.
    if !(high > 0.5 && high - low > 0.25) {
        return None;
    }
    let out: Vec<f32> = mask
        .iter()
        .map(|v| {
            let t = (((v - low) / (high - low) - 0.1) / 0.8).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect();
    let share = out.iter().sum::<f32>() / out.len() as f32;
    (0.005..0.85).contains(&share).then_some(out)
}

/// Where pixel `v` of `size` falls among the mask's points: the two around
/// it, and how far it is from the first.
fn place(v: usize, size: usize) -> (usize, usize, f32) {
    let p = ((v as f32 + 0.5) * SIDE as f32 / size as f32 - 0.5).clamp(0.0, SIDE as f32 - 1.0);
    let first = p as usize;
    (first, (first + 1).min(SIDE - 1), p - first as f32)
}

/// Smoothly between four points, two above two.
fn between([a, b, c, d]: [u8; 4], fx: f32, fy: f32) -> f32 {
    let row = |a: u8, b: u8| f32::from(a) * (1.0 - fx) + f32::from(b) * fx;
    row(a, b) * (1.0 - fy) + row(c, d) * fy
}

/// The mask at pixel `(x, y)` of a `w`×`h` picture, from 0 to 255.
fn at(mask: &[u8], x: usize, y: usize, w: usize, h: usize) -> f32 {
    let (x0, x1, fx) = place(x, w);
    let (y0, y1, fy) = place(y, h);
    let point = |x: usize, y: usize| mask[y * SIDE + x];
    between(
        [point(x0, y0), point(x1, y0), point(x0, y1), point(x1, y1)],
        fx,
        fy,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_without_a_subject_is_none() {
        assert!(stretch(&vec![0.01; SIDE * SIDE]).is_none());
        // Everything is the subject: nothing could go behind it.
        let mut full = vec![1.0; SIDE * SIDE];
        full[0] = 0.0;
        assert!(stretch(&full).is_none());
    }

    #[test]
    fn a_mask_is_stretched_over_the_picture() {
        let mut mask = vec![0.0; SIDE * SIDE];
        for row in mask.as_chunks_mut::<SIDE>().0 {
            row[SIDE / 2..].fill(1.0);
        }
        assert!(stretch(&mask).is_some(), "half of it is the subject");
        let subject = Subject::from_shape(1000, 100, |x, _| x > 0.5);
        assert!(!subject.is_at(10, 50) && subject.is_at(990, 50));
        assert!(!subject.is_at(1000, 50), "outside the picture");
        let white = IconImage {
            width: 1000,
            height: 100,
            bgra: vec![255; 400_000],
        };
        let cut = subject.cut_out(&white).map(|i| i.bgra).unwrap_or_default();
        assert_eq!(cut.len(), 400_000);
        assert_eq!(cut[50 * 4000 + 40..][..4], [0; 4]);
        assert_eq!(cut[50 * 4000 + 3960..][..4], [255; 4]);
        // Another picture than the one it was found in.
        let other = IconImage { width: 10, ..white };
        assert!(subject.cut_out(&other).is_none());
    }

    /// The network works: a bright disc on black is found where it is.
    #[test]
    #[ignore = "runs the network (slow without optimizations)"]
    fn finds_a_disc() {
        let (w, h) = (640_u32, 360_u32);
        let mut bgra = Vec::new();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let inside = (x - 320).pow(2) + (y - 180).pow(2) < 90 * 90;
                bgra.extend(if inside {
                    [60, 120, 250, 255]
                } else {
                    [20, 14, 12, 255]
                });
            }
        }
        let began = std::time::Instant::now();
        let image = IconImage {
            width: w,
            height: h,
            bgra,
        };
        let cut = Subject::find(&image).and_then(|s| s.cut_out(&image));
        println!("{:?}", began.elapsed());
        assert!(cut.is_some(), "a subject");
        let Some(cut) = cut else { return };
        let alpha = |x: usize, y: usize| cut.bgra[(y * w as usize + x) * 4 + 3];
        assert!(alpha(320, 180) > 200, "{}", alpha(320, 180));
        assert!(alpha(20, 20) < 40, "{}", alpha(20, 20));
    }
}
