//! Cropping the empty margins of pictures.

/// Crops the transparent margins of `frames`, each `width` by `height`
/// premultiplied BGRA pixels, to one square that keeps what any of them
/// shows centred, and gives the new width and height with the frames.
/// Frames with nothing to show, or not all of that size, are left as they
/// are.
#[must_use]
pub fn trim_transparent(width: u32, height: u32, frames: Vec<Vec<u8>>) -> (u32, u32, Vec<Vec<u8>>) {
    let (w, h) = (width as usize, height as usize);
    let size = w.checked_mul(h).and_then(|pixels| pixels.checked_mul(4));
    if frames.iter().any(|bgra| Some(bgra.len()) != size) {
        return (width, height, frames);
    }
    let alpha = |x: usize, y: usize| {
        frames
            .iter()
            .map(|bgra| bgra[(y * w + x) * 4 + 3])
            .max()
            .unwrap_or(0)
    };
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if alpha(x, y) > 24 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 > x1 || y0 > y1 {
        return (width, height, frames);
    }
    let side = (x1 - x0 + 1).max(y1 - y0 + 1);
    let left = x0.saturating_sub((side - (x1 - x0 + 1)) / 2);
    let top = y0.saturating_sub((side - (y1 - y0 + 1)) / 2);
    let frames = frames
        .into_iter()
        .map(|from| {
            let mut bgra = vec![0u8; side * side * 4];
            for y in 0..side {
                for x in 0..side {
                    let (sx, sy) = (left + x, top + y);
                    if sx < w && sy < h {
                        let at = (sy * w + sx) * 4;
                        let to = (y * side + x) * 4;
                        bgra[to..to + 4].copy_from_slice(&from[at..at + 4]);
                    }
                }
            }
            bgra
        })
        .collect();
    (side as u32, side as u32, frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: usize, height: usize, opaque: &[(usize, usize)]) -> Vec<u8> {
        let mut bgra = vec![0u8; width * height * 4];
        for &(x, y) in opaque {
            bgra[(y * width + x) * 4..][..4].copy_from_slice(&[255; 4]);
        }
        bgra
    }

    fn opaque(width: usize, bgra: &[u8]) -> Vec<(usize, usize)> {
        bgra.chunks(4)
            .enumerate()
            .filter(|(_, pixel)| pixel[3] > 0)
            .map(|(i, _)| (i % width, i / width))
            .collect()
    }

    #[test]
    fn the_crop_keeps_what_any_frame_shows() {
        let frames = vec![frame(8, 8, &[(2, 2)]), frame(8, 8, &[(5, 3)])];
        let (width, height, cropped) = trim_transparent(8, 8, frames);
        assert_eq!((width, height), (4, 4));
        assert_eq!(opaque(4, &cropped[0]), [(0, 1)]);
        assert_eq!(opaque(4, &cropped[1]), [(3, 2)]);
    }

    #[test]
    fn every_cropped_frame_has_the_same_size() {
        let frames = vec![
            frame(6, 4, &[(1, 1)]),
            frame(6, 4, &[]),
            frame(6, 4, &[(4, 2)]),
        ];
        let (width, height, cropped) = trim_transparent(6, 4, frames);
        assert_eq!(cropped.len(), 3);
        for bgra in &cropped {
            assert_eq!(bgra.len(), width as usize * height as usize * 4);
        }
    }

    #[test]
    fn a_wholly_transparent_picture_is_left_as_it_is() {
        let frames = vec![frame(5, 3, &[]), frame(5, 3, &[])];
        assert_eq!(trim_transparent(5, 3, frames.clone()), (5, 3, frames));
    }

    #[test]
    fn no_frames_stay_no_frames() {
        assert_eq!(trim_transparent(5, 3, Vec::new()), (5, 3, Vec::new()));
    }

    #[test]
    fn frames_of_the_wrong_size_are_left_as_they_are() {
        let frames = vec![frame(4, 4, &[(1, 1)]), vec![255; 8]];
        assert_eq!(trim_transparent(4, 4, frames.clone()), (4, 4, frames));
    }
}
