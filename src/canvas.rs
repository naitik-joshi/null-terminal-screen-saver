//! Painting tools shared by the scenes.
//!
//! Pictures use square units: one unit is a column wide and half a row tall, so
//! a 150×40 terminal is a 150×80 canvas. Terminals charge for every change of
//! colour along a row and nothing for the shape of a glyph, so everything here
//! finds edges with glyphs and leaves colours flat.

use crate::{
    scene::hash,
    terminal::{Cell, shape},
    theme::{INK, Ink, Mixer, VOID},
};

pub type Rgb = [f32; 3];
pub type Point = (f32, f32);

const LOWER: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub const fn hex(value: u32) -> Rgb {
    [
        (value >> 16 & 255) as f32 / 255.0,
        (value >> 8 & 255) as f32 / 255.0,
        (value & 255) as f32 / 255.0,
    ]
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}

pub fn add(a: Rgb, b: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + b[i] * amount)
}

pub fn scale(a: Rgb, amount: f32) -> Rgb {
    a.map(|v| v * amount)
}

/// 0 below `low`, 1 above `high`, and smooth in between. Reversed limits fall.
pub fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Frame-rate independent easing toward a target.
pub fn ease(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let fade = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (fade(x - x.floor()), fade(y - y.floor()));
    let lattice = |a: i32, b: i32| {
        (hash((a + ix) as u32 ^ ((b + iy) as u32).wrapping_mul(31_337)) >> 16) as f32 / 65_535.0
    };
    lerp(
        lerp(lattice(0, 0), lattice(1, 0), tx),
        lerp(lattice(0, 1), lattice(1, 1), tx),
        ty,
    )
}

/// Layered noise with ever finer detail, still from 0 to 1.
pub fn cloud(x: f32, y: f32, layers: u32) -> f32 {
    let (mut sum, mut weight, mut total) = (0.0, 1.0, 0.0);
    for layer in 0..layers {
        let zoom = (1 << layer) as f32;
        sum += noise(x * zoom + layer as f32 * 17.3, y * zoom) * weight;
        total += weight;
        weight *= 0.5;
    }
    sum / total
}

/// Distance from a point to a line segment.
pub fn segment(p: Point, a: Point, b: Point) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let along = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    (px - bx * along).hypot(py - by * along)
}

/// Signed distance to a closed outline. Negative inside.
pub fn polygon(p: Point, outline: &[Point]) -> f32 {
    let mut nearest = f32::MAX;
    let mut inside = false;
    let mut last = outline[outline.len() - 1];
    for &next in outline {
        nearest = nearest.min(segment(p, last, next));
        if (last.1 > p.1) != (next.1 > p.1)
            && p.0 < (next.0 - last.0) * (p.1 - last.1) / (next.1 - last.1) + last.0
        {
            inside = !inside;
        }
        last = next;
    }
    if inside { -nearest } else { nearest }
}

/// Round a closed outline by running a spline through its corners.
pub fn spline(corners: &[Point], detail: usize) -> Vec<Point> {
    let n = corners.len();
    let at = |i: usize| corners[i % n];
    (0..n * detail)
        .map(|step| {
            let (i, t) = (step / detail, (step % detail) as f32 / detail as f32);
            let (a, b, c, d) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
            let curve = |a: f32, b: f32, c: f32, d: f32| {
                b + 0.5
                    * t
                    * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
            };
            (curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1))
        })
        .collect()
}

/// Shapes a cell can take, as the lower or left part of a 4×8 sample grid.
/// The remaining part always takes the second colour, so halves and quarters
/// cover their mirror images too.
const PARTS: [(u32, char); 16] = [
    (0xf000_0000, '▁'),
    (0xff00_0000, '▂'),
    (0xfff0_0000, '▃'),
    (0xffff_0000, '▄'),
    (0xffff_f000, '▅'),
    (0xffff_ff00, '▆'),
    (0xffff_fff0, '▇'),
    (0x1111_1111, '▎'),
    (0x3333_3333, '▌'),
    (0x7777_7777, '▊'),
    (0x0000_3333, '▘'),
    (0x0000_cccc, '▝'),
    (0x3333_0000, '▖'),
    (0xcccc_0000, '▗'),
    (0xcccc_3333, '▚'),
    (0x0000_ffff, '▀'),
];

/// Split 32 samples between the two regions of whichever glyph fits best, and
/// average each region. A flat cell comes back as a single region.
pub fn fit<const N: usize>(samples: &[[f32; N]; 32]) -> (char, [f32; N], [f32; N]) {
    let mut sum = [0.0; N];
    for sample in samples {
        for (total, value) in sum.iter_mut().zip(sample) {
            *total += value;
        }
    }
    let energy = |sum: &[f32; N], count: f32| sum.iter().map(|v| v * v).sum::<f32>() / count;
    let flat = energy(&sum, 32.0);
    let mut best = (flat + 0.004, '█', sum.map(|v| v / 32.0), [0.0; N]);
    for (mask, glyph) in PARTS {
        let mut part = [0.0; N];
        let mut bits = mask;
        while bits != 0 {
            let sample = &samples[bits.trailing_zeros() as usize];
            for (total, value) in part.iter_mut().zip(sample) {
                *total += value;
            }
            bits &= bits - 1;
        }
        let count = mask.count_ones() as f32;
        let rest: [f32; N] = std::array::from_fn(|i| sum[i] - part[i]);
        let score = energy(&part, count) + energy(&rest, 32.0 - count);
        if score > best.0 {
            best = (
                score,
                glyph,
                part.map(|v| v / count),
                rest.map(|v| v / (32.0 - count)),
            );
        }
    }
    (best.1, best.2, best.3)
}

/// Put two colours into a fitted glyph.
pub fn compose(glyph: char, ink: Ink, rest: Ink) -> Cell {
    match glyph {
        _ if ink == rest => Cell::solid(ink),
        '█' => Cell::solid(ink),
        _ if ink == INK => Cell {
            glyph,
            ink: VOID,
            paper: rest,
        },
        _ => Cell {
            glyph,
            ink,
            paper: rest,
        },
    }
}

/// Paint a whole picture once. Flat cells are sampled lightly and anything with
/// an edge in it gets the full 4×8 grid.
pub fn paint(w: i32, h: i32, mixer: &Mixer, shader: impl Fn(f32, f32) -> Rgb) -> Vec<Cell> {
    let mut cells = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let at = |fx: f32, fy: f32| shader(x as f32 + fx, (y as f32 + fy) * 2.0);
            let quick: [Rgb; 5] = [
                at(0.12, 0.10),
                at(0.88, 0.10),
                at(0.50, 0.50),
                at(0.12, 0.90),
                at(0.88, 0.90),
            ];
            let spread = (0..3)
                .map(|i| {
                    let values = quick.iter().map(|q| q[i]);
                    values.clone().fold(0.0, f32::max) - values.fold(f32::MAX, f32::min)
                })
                .fold(0.0, f32::max);
            cells.push(if spread < 0.035 {
                Cell::solid(mixer.ink(std::array::from_fn(|i| {
                    quick.iter().map(|q| q[i]).sum::<f32>() / 5.0
                })))
            } else {
                let samples: [Rgb; 32] = std::array::from_fn(|i| {
                    at(
                        (i % 4) as f32 * 0.25 + 0.125,
                        (i / 4) as f32 * 0.125 + 0.0625,
                    )
                });
                let (glyph, a, b) = fit(&samples);
                compose(glyph, mixer.ink(a), mixer.ink(b))
            });
        }
    }
    cells
}

/// Stack flat layers in one column. Each entry is where a layer begins, in rows
/// from the top, and its colour. The last entry ends the stack. Edges land on
/// eighths of a row, and a thin stroke can sit at the top, middle or bottom.
pub fn strata(frame: &mut crate::terminal::Frame, x: i32, layers: &[(f32, Ink)]) {
    let (Some(&(top, _)), Some(&(bottom, _))) = (layers.first(), layers.last()) else {
        return;
    };
    let mut first = 0;
    for row in (top.floor() as i32).max(0)..(bottom.ceil() as i32).min(frame.h) {
        let start = row as f32;
        while first + 1 < layers.len() && layers[first + 1].0 <= start {
            first += 1;
        }
        // Clip the stack to this cell: where each colour begins and ends in it.
        let mut parts = [(0.0_f32, INK); 6];
        let mut count = 1;
        if layers[first].0 <= start {
            parts[0].1 = layers[first].1;
        }
        for &(at, ink) in &layers[first..] {
            let at = at - start;
            if at >= 1.0 || count == parts.len() {
                break;
            }
            if at > 0.0 && ink != parts[count - 1].1 {
                parts[count] = (at, ink);
                count += 1;
            }
        }
        let cell = stack(&parts[..count]);
        if cell != Cell::solid(INK) {
            frame.set(x, row, cell);
        }
    }
}

/// Show a few stacked colours with one glyph, giving up as little as possible.
fn stack(parts: &[(f32, Ink)]) -> Cell {
    let end = |i: usize| parts.get(i + 1).map_or(1.0, |part| part.0);
    // Bright colours are the ones an eye would miss.
    let worth = |i: usize| (end(i) - parts[i].0) * (0.35 + crate::theme::light_of(parts[i].1));
    let heaviest = |range: std::ops::Range<usize>| {
        range
            .max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
            .unwrap_or(0)
    };
    match parts.len() {
        1 => Cell::solid(parts[0].1),
        2 => split(parts[0].1, parts[1].1, parts[1].0),
        count => {
            let stroke = heaviest(0..count);
            let (from, to) = (parts[stroke].0, end(stroke));
            let inside = stroke > 0 && stroke + 1 < count;
            if inside && parts[stroke - 1].1 == parts[stroke + 1].1 && to - from < 0.45 {
                let (ink, around) = (parts[stroke].1, parts[stroke - 1].1);
                return match (from + to) * 0.5 {
                    middle if middle < 0.34 => split(ink, around, to - from),
                    middle if middle > 0.66 => split(around, ink, 1.0 - (to - from)),
                    _ => compose('━', ink, around),
                };
            }
            // Keep the edge that loses the least of what lies above and below it.
            let lost = |edge: usize| {
                let (above, below) = (heaviest(0..edge), heaviest(edge..count));
                (0..count)
                    .filter(|&i| i != above && i != below)
                    .map(worth)
                    .sum::<f32>()
            };
            let edge = (1..count)
                .min_by(|&a, &b| lost(a).total_cmp(&lost(b)))
                .unwrap_or(1);
            let (above, below) = (heaviest(0..edge), heaviest(edge..count));
            split(parts[above].1, parts[below].1, parts[edge].0)
        }
    }
}

/// One colour above an edge and another below it.
fn split(above: Ink, below: Ink, at: f32) -> Cell {
    match ((1.0 - at) * 8.0).round() as usize {
        0 => Cell::solid(above),
        8.. => Cell::solid(below),
        filled => compose(LOWER[filled], below, above),
    }
}

/// The best glyph for four quarters that hold at most a few different colours.
pub fn quarters(inks: [Ink; 4]) -> Cell {
    let first = inks[0];
    let Some(&other) = inks.iter().find(|&&ink| ink != first) else {
        return Cell::solid(first);
    };
    // With three colours in play, the odd one joins whoever is listed last.
    let mask = (0..4)
        .filter(|&i| inks[i] == first)
        .fold(0, |mask, i| mask | 1 << i);
    shape(mask, first, other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terminal::Frame, theme::shade};

    #[test]
    fn the_fitted_glyph_follows_the_edge() {
        let sample = |lit: fn(usize, usize) -> bool| {
            std::array::from_fn(|i| [f32::from(u8::from(lit(i % 4, i / 4)))])
        };
        assert_eq!(fit(&sample(|_, y| y >= 5)).0, '▃');
        assert_eq!(fit(&sample(|x, _| x < 1)).0, '▎');
        assert_eq!(fit(&sample(|x, y| x >= 2 && y < 4)).0, '▝');
        let (glyph, ink, _) = fit(&sample(|_, _| true));
        assert_eq!((glyph, ink), ('█', [1.0]));
        let (glyph, lower, upper) = fit(&sample(|_, y| y < 4));
        assert!(glyph == '▄' && lower == [0.0] && upper == [1.0]);
    }

    #[test]
    fn layers_meet_on_eighths_of_a_row() {
        let (a, b) = (shade(0, 1.0), shade(1, 1.0));
        let mut frame = Frame::new(1, 5);
        strata(&mut frame, 0, &[(1.25, a), (3.0, b), (4.0, INK)]);
        assert!(!frame.marked(0, 0));
        assert_eq!(
            frame.cell(0, 1),
            Some(Cell {
                glyph: '▆',
                ink: a,
                paper: INK
            })
        );
        assert_eq!(frame.cell(0, 2), Some(Cell::solid(a)));
        assert_eq!(frame.cell(0, 3), Some(Cell::solid(b)));
        assert!(!frame.marked(0, 4));
    }

    #[test]
    fn thin_strokes_keep_their_weight_wherever_they_land() {
        let ink = shade(4, 1.0);
        let glyph = |at: f32| {
            let mut frame = Frame::new(1, 1);
            strata(&mut frame, 0, &[(at, ink), (at + 0.25, INK)]);
            frame.cell(0, 0).unwrap()
        };
        assert_eq!(
            glyph(0.05),
            Cell {
                glyph: '▆',
                ink: VOID,
                paper: ink
            }
        );
        assert_eq!(
            glyph(0.40),
            Cell {
                glyph: '━',
                ink,
                paper: INK
            }
        );
        assert_eq!(
            glyph(0.72),
            Cell {
                glyph: '▂',
                ink,
                paper: INK
            }
        );
    }

    #[test]
    fn outlines_know_inside_from_outside() {
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        assert_eq!(polygon((2.0, 1.0), &square), -1.0);
        assert_eq!(polygon((6.0, 2.0), &square), 2.0);
    }
}
