//! Runs the small neural network of `assets/models`, and nothing else: the
//! eight operations it is made of, on the processor. Windows has an engine
//! for this, but which networks it takes depends on its version, and
//! trimmed-down installations lack it; this one works the same everywhere.

use std::collections::HashMap;

/// Planes of `h` rows of `w` numbers, one after another.
struct Tensor {
    planes: usize,
    h: usize,
    w: usize,
    data: Vec<f32>,
}

/// The last tensor of the network `model` (an ONNX file) for `input`, three
/// planes of `side`×`side`. `None` when the file is not one it can run.
pub fn run(model: &[u8], input: Vec<f32>, side: usize) -> Option<Vec<f32>> {
    let graph = message(model, 7).next()?;
    let weights: HashMap<&[u8], (Vec<usize>, Vec<f32>)> = message(graph, 5)
        .filter_map(|t| {
            let dims = numbers(t, 1);
            let data = message(t, 9).next()?.as_chunks::<4>().0;
            let data = data.iter().map(|b| f32::from_le_bytes(*b)).collect();
            Some((message(t, 8).next()?, (dims, data)))
        })
        .collect();
    let nodes: Vec<Node> = message(graph, 1).map(Node::read).collect();
    // How many times each tensor is still needed: the big ones go as soon
    // as nothing does.
    let mut needed: HashMap<&[u8], usize> = HashMap::new();
    for name in nodes.iter().flat_map(|n| &n.inputs) {
        *needed.entry(name).or_default() += 1;
    }
    let first = nodes.first()?.inputs.first()?;
    let mut tensors = HashMap::from([(
        *first,
        Tensor {
            planes: 3,
            h: side,
            w: side,
            data: input,
        },
    )]);
    let mut last = None;
    for node in &nodes {
        let out = node.output?;
        // What changes each number on its own does so where they are, when
        // nothing else needs them: no second copy.
        let name = *node.inputs.first()?;
        let alone: Option<fn(f32) -> f32> = match node.kind {
            b"Relu" => Some(|v| v.max(0.0)),
            b"Sigmoid" => Some(|v| 1.0 / (1.0 + (-v).exp())),
            b"Pad" => Some(|v| v),
            _ => None,
        };
        if let Some(f) = alone
            && needed.get(name) == Some(&1)
        {
            needed.remove(name);
            let mut t = tensors.remove(name)?;
            t.data.iter_mut().for_each(|v| *v = f(*v));
            tensors.insert(out, t);
            last = Some(out);
            continue;
        }
        let of = |n: usize| node.inputs.get(n).and_then(|name| tensors.get(name));
        let made = match node.kind {
            b"Conv" => {
                let (dims, kernel) = weights.get(node.inputs.get(1)?)?;
                let (_, bias) = weights.get(node.inputs.get(2)?)?;
                let size = *dims.get(2)?;
                let gap = node.numbers(b"dilations").first().copied().unwrap_or(1);
                convolve(of(0)?, kernel, bias, size, gap)?
            }
            b"Relu" | b"Sigmoid" | b"Pad" => map(of(0)?, alone?),
            b"MaxPool" => halve(of(0)?),
            b"Add" => {
                let (a, b) = (of(0)?, of(1)?);
                let data = a.data.iter().zip(&b.data).map(|(a, b)| a + b).collect();
                Tensor { data, ..*a }
            }
            b"Concat" => {
                let all = (0..node.inputs.len()).map(of).collect::<Option<Vec<_>>>()?;
                let first = all.first()?;
                Tensor {
                    planes: all.iter().map(|t| t.planes).sum(),
                    data: all.iter().flat_map(|t| &t.data).copied().collect(),
                    ..**first
                }
            }
            // Enlarging is written as a Pad and this (see
            // `scripts/simplify-model.py`): done at once here.
            b"ConvTranspose" => enlarge(of(0)?, *node.numbers(b"strides").first()?),
            _ => return None,
        };
        for name in &node.inputs {
            if let Some(left) = needed.get_mut(name) {
                *left -= 1;
                if *left == 0 {
                    tensors.remove(name);
                }
            }
        }
        tensors.insert(out, made);
        last = Some(out);
    }
    tensors.remove(last?).map(|t| t.data)
}

fn map(t: &Tensor, f: impl Fn(f32) -> f32) -> Tensor {
    Tensor {
        data: t.data.iter().map(|v| f(*v)).collect(),
        ..*t
    }
}

/// The largest of each four.
fn halve(t: &Tensor) -> Tensor {
    let (h, w) = (t.h / 2, t.w / 2);
    let mut data = Vec::with_capacity(t.planes * h * w);
    for plane in t.data.chunks_exact(t.h * t.w) {
        for pair in plane.chunks_exact(t.w * 2) {
            let (a, b) = pair.split_at(t.w);
            data.extend(
                a.as_chunks::<2>()
                    .0
                    .iter()
                    .zip(b.as_chunks::<2>().0)
                    .map(|(a, b)| a[0].max(a[1]).max(b[0]).max(b[1])),
            );
        }
    }
    Tensor { h, w, data, ..*t }
}

/// `by` times larger, smoothly between the points.
fn enlarge(t: &Tensor, by: usize) -> Tensor {
    let (h, w) = (t.h * by, t.w * by);
    let place = |v: usize, size: usize| {
        let p = ((v as f32 + 0.5) / by as f32 - 0.5).clamp(0.0, size as f32 - 1.0);
        let first = p as usize;
        (first, (first + 1).min(size - 1), p - first as f32)
    };
    let columns: Vec<_> = (0..w).map(|x| place(x, t.w)).collect();
    let mut data = Vec::with_capacity(t.planes * h * w);
    for plane in t.data.chunks_exact(t.h * t.w) {
        for y in 0..h {
            let (y0, y1, fy) = place(y, t.h);
            let (a, b) = (&plane[y0 * t.w..][..t.w], &plane[y1 * t.w..][..t.w]);
            data.extend(columns.iter().map(|&(x0, x1, fx)| {
                let top = a[x0] + (a[x1] - a[x0]) * fx;
                let bottom = b[x0] + (b[x1] - b[x0]) * fx;
                top + (bottom - top) * fy
            }));
        }
    }
    Tensor { h, w, data, ..*t }
}

/// Every plane made of a `size`×`size` look (1 or 3, its points `gap`
/// apart) at all of `t`'s, on half of the processor's threads.
fn convolve(t: &Tensor, kernel: &[f32], bias: &[f32], size: usize, gap: usize) -> Option<Tensor> {
    let planes = bias.len();
    if !matches!(size, 1 | 3) || kernel.len() != planes * t.planes * size * size {
        return None;
    }
    // With room for the look to reach past the edges.
    let edge = (size / 2) * gap;
    let (ph, pw) = (t.h + edge * 2, t.w + edge * 2);
    let mut padded = vec![0.0; t.planes * ph * pw];
    for (from, to) in t
        .data
        .chunks_exact(t.h * t.w)
        .zip(padded.chunks_exact_mut(ph * pw))
    {
        for (from, to) in from
            .chunks_exact(t.w)
            .zip(to.chunks_exact_mut(pw).skip(edge))
        {
            to[edge..edge + t.w].copy_from_slice(from);
        }
    }
    let look = Look {
        input: &padded,
        planes: t.planes,
        stride: pw,
        plane: ph * pw,
        h: t.h,
        w: t.w,
        size,
        gap,
    };
    let mut data = vec![0.0; planes * t.h * t.w];
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get() / 2)
        .clamp(1, 4);
    let share = planes.div_ceil(threads);
    std::thread::scope(|scope| {
        for ((out, kernel), bias) in data
            .chunks_mut(share * t.h * t.w)
            .zip(kernel.chunks(share * t.planes * size * size))
            .zip(bias.chunks(share))
        {
            let look = &look;
            scope.spawn(move || look.planes(out, kernel, bias));
        }
    });
    Some(Tensor { planes, data, ..*t })
}

struct Look<'a> {
    input: &'a [f32],
    planes: usize,
    stride: usize,
    plane: usize,
    h: usize,
    w: usize,
    size: usize,
    gap: usize,
}

impl Look<'_> {
    fn planes(&self, out: &mut [f32], kernel: &[f32], bias: &[f32]) {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") {
            // SAFETY: The processor has just said it knows AVX2.
            return unsafe { self.planes_wide(out, kernel, bias) };
        }
        self.planes_any(out, kernel, bias);
    }

    /// The same, eight numbers at a time.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    fn planes_wide(&self, out: &mut [f32], kernel: &[f32], bias: &[f32]) {
        self.planes_any(out, kernel, bias);
    }

    #[inline(always)]
    fn planes_any(&self, out: &mut [f32], kernel: &[f32], bias: &[f32]) {
        let each = self.size * self.size;
        for ((out, kernel), bias) in out
            .chunks_exact_mut(self.h * self.w)
            .zip(kernel.chunks_exact(self.planes * each))
            .zip(bias)
        {
            for (y, out) in out.chunks_exact_mut(self.w).enumerate() {
                out.fill(*bias);
                for (n, k) in kernel.chunks_exact(each).enumerate() {
                    let from = n * self.plane + y * self.stride;
                    if let [k] = k {
                        for (o, v) in out.iter_mut().zip(&self.input[from..]) {
                            *o += k * v;
                        }
                    } else {
                        self.row(out, k, from);
                    }
                }
            }
        }
    }

    /// Adds to `out` what a 3×3 look sees, its corner starting at `from`.
    #[inline(always)]
    fn row(&self, out: &mut [f32], k: &[f32], from: usize) {
        let w = out.len();
        let at = |row: usize, column: usize| {
            &self.input[from + (row * self.stride + column) * self.gap..][..w]
        };
        let (a, b, c) = (at(0, 0), at(0, 1), at(0, 2));
        let (d, e, f) = (at(1, 0), at(1, 1), at(1, 2));
        let (g, h, i) = (at(2, 0), at(2, 1), at(2, 2));
        let k: &[f32; 9] = match k.try_into() {
            Ok(k) => k,
            Err(_) => return,
        };
        for x in 0..w {
            out[x] += (k[0] * a[x] + k[1] * b[x] + k[2] * c[x])
                + (k[3] * d[x] + k[4] * e[x] + k[5] * f[x])
                + (k[6] * g[x] + k[7] * h[x] + k[8] * i[x]);
        }
    }
}

// ---- the file ------------------------------------------------------------

struct Node<'a> {
    kind: &'a [u8],
    inputs: Vec<&'a [u8]>,
    output: Option<&'a [u8]>,
    bytes: &'a [u8],
}

impl<'a> Node<'a> {
    fn read(bytes: &'a [u8]) -> Self {
        Self {
            kind: message(bytes, 4).next().unwrap_or_default(),
            inputs: message(bytes, 1).collect(),
            output: message(bytes, 2).next(),
            bytes,
        }
    }

    /// Its setting `name`, a list of numbers.
    fn numbers(&self, name: &[u8]) -> Vec<usize> {
        message(self.bytes, 5)
            .find(|a| message(a, 1).next() == Some(name))
            .map_or_else(Vec::new, |a| numbers(a, 8))
    }
}

/// One field of a protocol buffers message.
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

/// The next `n` bytes.
fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = bytes.split_at_checked(n)?;
    *bytes = rest;
    Some(head)
}

fn fields(mut bytes: &[u8]) -> impl Iterator<Item = (u64, Field<'_>)> {
    std::iter::from_fn(move || {
        let key = varint(&mut bytes)?;
        let field = match key & 7 {
            0 => Field::Number(varint(&mut bytes)?),
            1 => Field::Bytes(take(&mut bytes, 8)?),
            2 => {
                let n = usize::try_from(varint(&mut bytes)?).ok()?;
                Field::Bytes(take(&mut bytes, n)?)
            }
            5 => Field::Bytes(take(&mut bytes, 4)?),
            _ => return None,
        };
        Some((key >> 3, field))
    })
}

/// The fields `number` of a message that are text, data or messages.
fn message(bytes: &[u8], number: u64) -> impl Iterator<Item = &[u8]> {
    fields(bytes).filter_map(move |(n, field)| match field {
        Field::Bytes(bytes) if n == number => Some(bytes),
        _ => None,
    })
}

/// The list of numbers `number` of a message, written together or not.
fn numbers(bytes: &[u8], number: u64) -> Vec<usize> {
    let mut out = Vec::new();
    for (n, field) in fields(bytes) {
        match field {
            Field::Number(v) if n == number => out.push(v as usize),
            Field::Bytes(mut packed) if n == number => {
                while let Some(v) = varint(&mut packed) {
                    out.push(v as usize);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlarging_keeps_the_edges_and_blends_between() {
        let t = Tensor {
            planes: 1,
            h: 1,
            w: 2,
            data: vec![0.0, 4.0],
        };
        let out = enlarge(&t, 2);
        assert_eq!((out.h, out.w), (2, 4));
        assert_eq!(&out.data[..4], &[0.0, 1.0, 3.0, 4.0]);
    }

    #[test]
    fn a_look_reaches_its_neighbours() {
        let t = Tensor {
            planes: 1,
            h: 3,
            w: 3,
            data: (1..=9_u8).map(f32::from).collect(),
        };
        // The sum of all nine, plus one.
        let out = convolve(&t, &[1.0; 9], &[1.0], 3, 1).map(|t| t.data);
        let want = [13., 22., 17., 28., 46., 34., 25., 40., 29.];
        assert_eq!(out.as_deref(), Some(&want[..]));
        // Two apart, the middle sees only itself.
        let out = convolve(&t, &[1.0; 9], &[0.0], 3, 2).map(|t| t.data[4]);
        assert_eq!(out, Some(5.0));
    }

    #[test]
    fn rubbish_is_not_a_network() {
        assert!(run(&[], vec![0.0; 12], 2).is_none());
        assert!(run(&[0xff; 40], vec![0.0; 12], 2).is_none());
    }
}
