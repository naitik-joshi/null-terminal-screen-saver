//! Painting tools shared by the scenes.
//!
//! Pictures use square units: one unit is a column wide and half a row tall, so
//! a 150×40 terminal is a 150×80 canvas. Terminals charge for every change of
//! colour along a row and nothing for the shape of a glyph, so everything here
//! finds edges with glyphs and leaves colours flat.

use crate::{
    scene::hash,
    terminal::{Cell, Frame, shape},
    theme::{INK, Ink, Mixer, RAMP, VOID},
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

/// A colour on one of the scene's own ramps, given by its two ends. It lands on
/// a step the ramp really has, so no other colour can be a closer match.
pub fn ramp(low: u32, high: u32, light: f32) -> Rgb {
    let steps = (RAMP - 1) as f32;
    let light = (light.clamp(0.0, 1.0) * steps).round() / steps;
    blend(hex(low), hex(high), light)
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
    segment_squared(p, a, b).sqrt()
}

fn segment_squared(p: Point, a: Point, b: Point) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let along = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    let (x, y) = (px - bx * along, py - by * along);
    x * x + y * y
}

/// Signed distance to a closed outline. Negative inside.
pub fn polygon(p: Point, outline: &[Point]) -> f32 {
    let mut nearest = f32::MAX;
    let mut inside = false;
    let mut last = outline[outline.len() - 1];
    for &next in outline {
        nearest = nearest.min(segment_squared(p, last, next));
        if (last.1 > p.1) != (next.1 > p.1)
            && p.0 < (next.0 - last.0) * (p.1 - last.1) / (next.1 - last.1) + last.0
        {
            inside = !inside;
        }
        last = next;
    }
    let nearest = nearest.sqrt();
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

/// The same choice for a plain outline, where each sample is in or out. Gives
/// the glyph and how much of its ink and its paper is inside.
fn fit_mask(inside: u32) -> (char, f32, f32) {
    let sum = inside.count_ones() as f32;
    let mut best = (sum * sum / 32.0 + 0.004, '█', sum / 32.0, 0.0);
    for (mask, glyph) in PARTS {
        let count = mask.count_ones() as f32;
        let part = (inside & mask).count_ones() as f32;
        let rest = sum - part;
        let score = part * part / count + rest * rest / (32.0 - count);
        if score > best.0 {
            best = (score, glyph, part / count, rest / (32.0 - count));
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

/// One cell of a painting, sampled lightly when flat and on the full 4×8 grid
/// when there is an edge in it. Coordinates are in square units.
fn render(x: i32, y: i32, mixer: &Mixer, crisp: bool, shader: &impl Fn(f32, f32) -> Rgb) -> Cell {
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
    if spread < 0.035 {
        return Cell::solid(if crisp {
            mixer.exactly(quick[2])
        } else {
            mixer.ink(std::array::from_fn(|i| {
                quick.iter().map(|q| q[i]).sum::<f32>() / 5.0
            }))
        });
    }
    let samples: [Rgb; 32] = std::array::from_fn(|i| {
        at(
            (i % 4) as f32 * 0.25 + 0.125,
            (i / 4) as f32 * 0.125 + 0.0625,
        )
    });
    let (glyph, mut a, mut b) = fit(&samples);
    if crisp {
        let apart = |p: Rgb, q: Rgb| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>();
        for side in [&mut a, &mut b] {
            let mean = *side;
            let nearest = samples
                .iter()
                .min_by(|p, q| apart(**p, mean).total_cmp(&apart(**q, mean)));
            *side = *nearest.unwrap_or(&mean);
        }
        return compose(glyph, mixer.exactly(a), mixer.exactly(b));
    }
    compose(glyph, mixer.ink(a), mixer.ink(b))
}

/// Where a drawing sits on screen. Drawings are 150 units wide and 80 tall with
/// the origin in the middle, and scale to fit. Anything wider or taller shows
/// more of their surroundings.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub cx: f32,
    pub cy: f32,
    pub unit: f32,
    pub w: i32,
    pub h: i32,
}

impl View {
    pub fn of(f: &Frame) -> Self {
        let (w, h) = (f.w as f32, f.h as f32 * 2.0);
        Self {
            cx: w * 0.5,
            cy: h * 0.5,
            unit: (w / 150.0).min(h / 80.0),
            w: f.w,
            h: f.h,
        }
    }

    /// The height of the middle of whichever cell row `y` falls in. Shading that
    /// asks for this changes between rows and never inside one.
    pub fn level(&self, y: f32) -> f32 {
        self.local(0.0, (self.row(y).floor() + 0.5) * 2.0).1
    }

    /// The same view with the drawing at a fraction of its size and moved down.
    pub fn inset(mut self, size: f32, down: f32) -> Self {
        self.cy += down * self.unit;
        self.unit *= size;
        self
    }

    /// From square screen units to the drawing.
    pub fn local(&self, x: f32, y: f32) -> Point {
        ((x - self.cx) / self.unit, (y - self.cy) / self.unit)
    }

    /// The middle of a cell, such as the pointer's.
    pub fn cell(&self, (x, y): (i32, i32)) -> Point {
        self.local(x as f32 + 0.5, y as f32 * 2.0 + 1.0)
    }

    /// The screen column for a position in the drawing.
    pub fn col(&self, x: f32) -> f32 {
        self.cx + x * self.unit
    }

    /// The screen row, in whole cells and fractions of one.
    pub fn row(&self, y: f32) -> f32 {
        (self.cy + y * self.unit) * 0.5
    }

    /// Edges of the visible area, in the drawing's own units.
    pub fn left(&self) -> f32 {
        -self.cx / self.unit
    }

    pub fn bottom(&self) -> f32 {
        (self.h as f32 * 2.0 - self.cy) / self.unit
    }

    /// Cells touched by a box in the drawing, clipped to the screen.
    fn cells(&self, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> (i32, i32, i32, i32) {
        (
            (self.col(x0).floor() as i32).max(0),
            (self.row(y0).floor() as i32).max(0),
            (self.col(x1).ceil() as i32).min(self.w),
            (self.row(y1).ceil() as i32).min(self.h),
        )
    }
}

/// A picture painted once for each screen size and then only copied.
pub struct Picture {
    pub mixer: Mixer,
    crisp: bool,
    view: Option<View>,
    cells: Vec<Cell>,
    front: Vec<i32>,
}

impl Picture {
    pub fn new(scheme: &crate::theme::Scheme) -> Self {
        Self {
            mixer: Mixer::new(scheme),
            crisp: false,
            view: None,
            cells: Vec::new(),
            front: Vec::new(),
        }
    }

    /// For flat artwork: keep only colours that are really in the drawing and
    /// blend none at the edges, so a pair of tones stays a pair.
    pub fn flat(scheme: &crate::theme::Scheme) -> Self {
        Self {
            crisp: true,
            ..Self::new(scheme)
        }
    }

    /// Show the picture, painting it first if the screen has changed size.
    /// Returns whether it had to.
    pub fn show(
        &mut self,
        f: &mut Frame,
        view: &View,
        shader: impl Fn(Point) -> Rgb + Sync,
    ) -> bool {
        let fresh = self.prepare(view, shader);
        f.blit(&self.cells);
        fresh
    }

    /// Paint again even if the size has not changed.
    pub fn repaint(&mut self, view: &View, shader: impl Fn(Point) -> Rgb + Sync) {
        self.view = None;
        self.prepare(view, shader);
    }

    /// Paint without showing. Rows are shared between a few threads, so even a
    /// large screen is ready within a frame or two.
    pub fn prepare(&mut self, view: &View, shader: impl Fn(Point) -> Rgb + Sync) -> bool {
        if self.view == Some(*view) {
            return false;
        }
        self.view = Some(*view);
        self.cells = vec![Cell::solid(INK); (view.w * view.h) as usize];
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 6);
        let w = view.w as usize;
        let rows = std::sync::Mutex::new(self.cells.chunks_mut(w).enumerate());
        let (mixer, crisp) = (&self.mixer, self.crisp);
        let shader = |x: f32, y: f32| shader(view.local(x, y));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some((y, row)) = rows.lock().ok().and_then(|mut rows| rows.next()) {
                        for (x, cell) in row.iter_mut().enumerate() {
                            *cell = render(x as i32, y as i32, mixer, crisp, &shader);
                        }
                    }
                });
            }
        });
        if crisp {
            straighten(&mut self.cells, view.w);
        }
        true
    }

    /// Mark the parts of the picture that stand in front of something live.
    pub fn front(&mut self, view: &View, inside: impl Fn(Point) -> bool) {
        self.front = Self::mark(view, inside);
    }

    /// The same for a picture with more than one layer that lives.
    pub fn mark(view: &View, inside: impl Fn(Point) -> bool) -> Vec<i32> {
        (0..view.w * view.h)
            .filter(|i| inside(view.cell((i % view.w, i / view.w))))
            .collect()
    }

    /// Put those parts back after drawing behind them.
    pub fn cover(&self, f: &mut Frame) {
        self.restore(f, &self.front);
    }

    pub fn restore(&self, f: &mut Frame, cells: &[i32]) {
        for &i in cells {
            f.set(i % f.w, i / f.w, self.cells[i as usize]);
        }
    }

    pub fn cell(&self, x: i32, y: i32) -> Option<Cell> {
        let view = self.view?;
        let inside = x >= 0 && y >= 0 && x < view.w && y < view.h;
        inside.then(|| self.cells[(y * view.w + x) as usize])
    }
}

/// Move long upright edges to the nearest cell. A glyph that splits a cell down
/// the middle can leave a pixel open at its top, and a post or a door frame made
/// of them would come out dashed.
fn straighten(cells: &mut [Cell], w: i32) {
    const LONG: usize = 5;
    let w = w as usize;
    let h = cells.len() / w.max(1);
    // The colours left and right of the split, and how far across it is.
    let split = |cell: Cell| match cell.glyph {
        '▎' => Some((cell.ink, cell.paper, 1)),
        '▌' => Some((cell.ink, cell.paper, 2)),
        '▊' => Some((cell.ink, cell.paper, 3)),
        '▐' => Some((cell.paper, cell.ink, 2)),
        _ => None,
    };
    for x in 0..w {
        let mut y = 0;
        while y < h {
            let Some((_, _, at)) = split(cells[y * w + x]) else {
                y += 1;
                continue;
            };
            let same = |y: &usize| split(cells[y * w + x]).is_some_and(|cell| cell.2 == at);
            let end = y + (y..h).take_while(same).count();
            if end - y >= LONG {
                for row in y..end {
                    let i = row * w + x;
                    let Some((left, right, _)) = split(cells[i]) else {
                        continue;
                    };
                    // Halves always give way to the right, so that a line two
                    // halves wide becomes one cell and not two or none.
                    let keep_right = at <= 2;
                    let (gone, beside) = if keep_right {
                        (left, (x > 0).then(|| cells[i - 1]))
                    } else {
                        (right, (x + 1 < w).then(|| cells[i + 1]))
                    };
                    // A line thinner than a cell has nowhere else to go.
                    let goes_on = beside.is_none_or(|cell| cell.ink == gone || cell.paper == gone);
                    if goes_on || at == 2 {
                        cells[i] = Cell::solid(if keep_right { right } else { left });
                    }
                }
            }
            y = end;
        }
    }
}

/// Light one picture through the shape of another: cells inside the beam come
/// from `lit`. Edges follow quarter cells wherever both sides are flat.
pub fn reveal(f: &mut Frame, view: &View, lit: &Picture, inside: impl Fn(Point) -> bool) {
    for y in 0..view.h {
        for x in 0..view.w {
            let quarter = |i: i32| {
                let (fx, fy) = ((i % 2) as f32 * 0.5 + 0.25, (i / 2) as f32 + 0.5);
                inside(view.local(x as f32 + fx, y as f32 * 2.0 + fy))
            };
            let mask = (0..4).fold(0, |mask, i| mask | usize::from(quarter(i)) << i);
            if mask == 0 {
                continue;
            }
            let (Some(bright), Some(dark)) = (lit.cell(x, y), f.cell(x, y)) else {
                continue;
            };
            match (bright.flat(), dark.flat()) {
                (Some(a), Some(b)) if mask != 15 && a != b => f.set(x, y, shape(mask, a, b)),
                _ if mask.count_ones() >= 2 => f.set(x, y, bright),
                _ => {}
            }
        }
    }
}

/// Lay a shape over the picture. `distance` is negative inside it, and `ink`
/// picks one colour for each cell. The distance may fall short of the true one
/// but must not exceed it along a row: far from an edge, whole stretches are
/// skipped or filled on the strength of it.
pub fn stamp(
    f: &mut Frame,
    view: &View,
    area: (f32, f32, f32, f32),
    distance: impl Fn(Point) -> f32,
    ink: impl Fn(Point) -> Ink,
) {
    trace(view, area, distance, |x, y, inside| {
        press(f, x, y, inside, ink(view.cell((x, y))));
    });
}

/// A shape worked out once and laid down many times, for things at rest.
pub struct Stencil(Vec<(i32, i32, u32)>);

impl Stencil {
    pub fn cut(view: &View, area: (f32, f32, f32, f32), distance: impl Fn(Point) -> f32) -> Self {
        let mut cells = Vec::new();
        trace(view, area, distance, |x, y, inside| {
            cells.push((x, y, inside));
        });
        Self(cells)
    }

    pub fn lay(&self, f: &mut Frame, view: &View, ink: impl Fn(Point) -> Ink) {
        for &(x, y, inside) in &self.0 {
            press(f, x, y, inside, ink(view.cell((x, y))));
        }
    }
}

/// A shape with its colours, for slow things that are worked out a few times a
/// second and laid down in every frame.
#[derive(Default)]
pub struct Decal(Vec<(i32, i32, u32, Ink)>);

impl Decal {
    pub fn add(
        &mut self,
        view: &View,
        area: (f32, f32, f32, f32),
        distance: impl Fn(Point) -> f32,
        ink: impl Fn(Point) -> Ink,
    ) {
        trace(view, area, distance, |x, y, inside| {
            self.0.push((x, y, inside, ink(view.cell((x, y)))));
        });
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn lay(&self, f: &mut Frame) {
        for &(x, y, inside, ink) in &self.0 {
            press(f, x, y, inside, ink);
        }
    }
}

/// Visit every cell a shape touches, with the samples that fall inside it.
fn trace(
    view: &View,
    area: (f32, f32, f32, f32),
    distance: impl Fn(Point) -> f32,
    mut visit: impl FnMut(i32, i32, u32),
) {
    let (x0, y0, x1, y1) = view.cells(area);
    let reach = 1.15 / view.unit;
    for y in y0..y1 {
        let mut x = x0;
        while x < x1 {
            let near = distance(view.cell((x, y)));
            let clear = ((near.abs() - reach) * view.unit).min(4096.0);
            if clear > 0.0 {
                let stretch = (x + 1 + clear as i32).min(x1);
                if near < 0.0 {
                    (x..stretch).for_each(|x| visit(x, y, u32::MAX));
                }
                x = stretch;
                continue;
            }
            let inside = (0..32).fold(0, |inside, i| {
                let fx = x as f32 + (i % 4) as f32 * 0.25 + 0.125;
                let fy = y as f32 * 2.0 + (i / 4) as f32 * 0.25 + 0.125;
                inside | u32::from(distance(view.local(fx, fy)) < 0.0) << i
            });
            if inside != 0 {
                visit(x, y, inside);
            }
            x += 1;
        }
    }
}

fn press(f: &mut Frame, x: i32, y: i32, inside: u32, ink: Ink) {
    if inside == u32::MAX {
        f.set(x, y, Cell::solid(ink));
        return;
    }
    let below = f.cell(x, y).map_or(INK, Cell::base);
    let (glyph, a, b) = fit_mask(inside);
    match (a >= 0.5, b >= 0.5) {
        (true, true) => f.set(x, y, Cell::solid(ink)),
        (true, false) => f.set(x, y, compose(glyph, ink, below)),
        (false, true) if glyph != '█' => f.set(x, y, compose(glyph, below, ink)),
        _ => {}
    }
}

/// Signed distance to a box with rounded corners.
pub fn slab(p: Point, center: Point, half: Point, round: f32) -> f32 {
    let (x, y) = (
        (p.0 - center.0).abs() - half.0 + round,
        (p.1 - center.1).abs() - half.1 + round,
    );
    let (ox, oy) = (x.max(0.0), y.max(0.0));
    (ox * ox + oy * oy).sqrt() + x.max(y).min(0.0) - round
}

/// Signed distance to a circle.
pub fn disc(p: Point, center: Point, radius: f32) -> f32 {
    let (x, y) = (p.0 - center.0, p.1 - center.1);
    (x * x + y * y).sqrt() - radius
}

/// Turn a point about the origin.
pub fn turn((x, y): Point, angle: f32) -> Point {
    let (s, c) = angle.sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// Stack flat layers in one column. Each entry is where a layer begins, in rows
/// from the top, and its colour. The last entry ends the stack. Edges land on
/// eighths of a row, and a thin stroke can sit at the top, middle or bottom.
pub fn strata(frame: &mut Frame, x: i32, layers: &[(f32, Ink)]) {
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
        // Whatever lies behind shows through above and below the stack.
        if let Some(below) = frame.cell(x, row).map(Cell::base)
            && below != INK
        {
            for part in &mut parts[..count] {
                if part.1 == INK {
                    part.1 = below;
                }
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

/// A grid of square dots for fine drawing, two across and four down in every
/// cell. Each cell then takes the one glyph that loses the least.
#[derive(Default)]
pub struct Raster {
    pub w: i32,
    pub h: i32,
    dots: Vec<Ink>,
}

/// Parts of a 2×4 cell a glyph can fill, from the top left dot across and down.
const DOTS: [(u8, char); 8] = [
    (0b1100_0000, '▂'),
    (0b1111_0000, '▄'),
    (0b1111_1100, '▆'),
    (0b0101_0101, '▌'),
    (0b0000_0101, '▘'),
    (0b0000_1010, '▝'),
    (0b0101_0000, '▖'),
    (0b1010_0000, '▗'),
];

impl Raster {
    /// Match the screen and start empty.
    pub fn begin(&mut self, f: &Frame) {
        (self.w, self.h) = (f.w * 2, f.h * 4);
        self.dots.clear();
        self.dots.resize((self.w * self.h) as usize, INK);
    }

    /// Every dot in reading order, for shapes that cover the screen.
    pub fn dots(&mut self) -> &mut [Ink] {
        &mut self.dots
    }

    /// Put the drawing on screen. Empty dots show whatever is there already.
    pub fn show(&self, f: &mut Frame) {
        for y in 0..f.h {
            for x in 0..f.w {
                let first = ((y * 4) * self.w + x * 2) as usize;
                let wide = self.w as usize;
                let dots: [Ink; 8] =
                    std::array::from_fn(|i| self.dots[first + i / 2 * wide + i % 2]);
                if dots != [INK; 8] {
                    let below = f.cell(x, y).map_or(INK, Cell::base);
                    f.set(x, y, gather(dots, below));
                }
            }
        }
    }
}

/// One cell for eight dots. Two colours stay, and any other joins the closer.
fn gather(dots: [Ink; 8], below: Ink) -> Cell {
    let dots = dots.map(|ink| if ink == INK { below } else { ink });
    let count = |ink: Ink| dots.iter().filter(|&&dot| dot == ink).count();
    let first = dots[0];
    if dots == [first; 8] {
        return Cell::solid(first);
    }
    let most = dots.iter().copied().max_by_key(|&ink| count(ink));
    let most = most.unwrap_or(first);
    let light = crate::theme::light_of;
    // Of the rest, what stands out the most is what an eye would miss.
    let worth = |ink: Ink| count(ink) as f32 * (0.15 + (light(ink) - light(most)).abs());
    let rest = dots.iter().copied().filter(|&ink| ink != most);
    let other = rest.max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
    let other = other.unwrap_or(first);
    let mask = (0..8).fold(0_u8, |mask, i| {
        let near = |ink: Ink| (light(dots[i]) - light(ink)).abs();
        let joins = dots[i] == other || dots[i] != most && near(other) < near(most);
        mask | u8::from(joins) << i
    });
    let lit = mask.count_ones();
    if lit == 7 {
        return Cell::solid(other);
    }
    // One bright dot shows, and one dark dot in a bright cell does not.
    if lit == 1 && light(other) < light(most) {
        return Cell::solid(most);
    }
    // A hairline through the middle has a glyph of its own.
    if mask == 0b0000_1100 || mask == 0b0011_0000 {
        return compose('━', other, most);
    }
    let (wrong, glyph, turned) = DOTS
        .iter()
        .flat_map(|&(shape, glyph)| {
            let wrong = (mask ^ shape).count_ones();
            [(wrong, glyph, false), (8 - wrong, glyph, true)]
        })
        .min_by_key(|&(wrong, ..)| wrong)
        .unwrap_or((8, ' ', false));
    match (turned, wrong) {
        (true, _) => compose(glyph, most, other),
        (false, _) => compose(glyph, other, most),
    }
}

/// Something small and bright that flies, falls and goes out.
#[derive(Clone, Copy)]
pub struct Spark {
    /// Position in columns and half rows, like everything else drawn here.
    pub at: Point,
    pub speed: Point,
    pub age: f32,
    pub life: f32,
    pub seed: u32,
}

impl Spark {
    /// A steady random number from 0 to 1 for each of a few purposes.
    pub fn chance(&self, purpose: u32) -> f32 {
        (hash(self.seed ^ purpose.wrapping_mul(0x9e37)) >> 8 & 0xffff) as f32 / 65_535.0
    }
}

#[derive(Default)]
pub struct Sparks {
    list: Vec<Spark>,
    thrown: u32,
}

impl Sparks {
    /// The most that ever fly at once.
    const MOST: usize = 220;

    pub fn throw(&mut self, at: Point, speed: Point, life: f32) {
        self.thrown = self.thrown.wrapping_add(1);
        if self.list.len() < Self::MOST {
            self.list.push(Spark {
                at,
                speed,
                age: 0.0,
                life,
                seed: hash(self.thrown),
            });
        }
    }

    /// Throw many at once, in every direction.
    pub fn burst(&mut self, at: Point, count: usize, speed: f32, life: f32) {
        for _ in 0..count {
            let seed = hash(self.thrown.wrapping_mul(2_654_435_761));
            let part = |shift: u32| (seed >> shift & 1023) as f32 / 1023.0;
            let (sin, cos) = (part(0) * std::f32::consts::TAU).sin_cos();
            let pace = speed * (0.25 + part(10) * 0.75);
            self.throw(at, (cos * pace, sin * pace), life * (0.5 + part(20) * 0.5));
        }
    }

    /// Move everything on. `fall` pulls down, or up if it is negative.
    pub fn fly(&mut self, dt: f32, fall: f32, drag: f32) {
        let keep = (-drag * dt).exp();
        for spark in &mut self.list {
            spark.age += dt;
            spark.speed = (spark.speed.0 * keep, spark.speed.1 * keep + fall * dt);
            spark.at.0 += spark.speed.0 * dt;
            spark.at.1 += spark.speed.1 * dt;
        }
        self.list.retain(|spark| spark.age < spark.life);
    }

    /// Draw them all. Against something already bright they do not show.
    pub fn draw(&self, f: &mut Frame, ink: impl Fn(&Spark) -> Ink) {
        for spark in &self.list {
            if f.lit(spark.at.0.floor() as i32, (spark.at.1 * 0.5).floor() as i32) {
                continue;
            }
            let ink = ink(spark);
            if ink != INK {
                f.speck(
                    (spark.at.0 * 2.0).floor() as i32,
                    spark.at.1.floor() as i32,
                    ink,
                );
            }
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// For anything that steers them besides speed and gravity.
    pub fn each(&mut self) -> impl Iterator<Item = &mut Spark> {
        self.list.iter_mut()
    }
}

/// One column of the screen in eighths of a row. Shapes are filled in from back
/// to front and the finished column is put on screen in one go.
#[derive(Default)]
pub struct Pillar {
    slots: Vec<Ink>,
    used: std::ops::Range<usize>,
    layers: Vec<(f32, Ink)>,
}

impl Pillar {
    pub fn begin(&mut self, f: &Frame) {
        self.slots.clear();
        self.slots.resize(f.h as usize * 8, INK);
        self.used = self.slots.len()..0;
    }

    /// Colour everything between two heights, given in rows from the top.
    pub fn fill(&mut self, top: f32, bottom: f32, ink: Ink) {
        let slot = |at: f32| ((at * 8.0).round().max(0.0) as usize).min(self.slots.len());
        let (from, to) = (slot(top), slot(bottom));
        if from < to {
            self.slots[from..to].fill(ink);
            self.used = self.used.start.min(from)..self.used.end.max(to);
        }
    }

    pub fn show(&mut self, f: &mut Frame, x: i32) {
        self.layers.clear();
        let mut last = None;
        for slot in self.used.clone() {
            if last != Some(self.slots[slot]) {
                last = Some(self.slots[slot]);
                self.layers.push((slot as f32 / 8.0, self.slots[slot]));
            }
        }
        if last.is_some() {
            self.layers.push((self.used.end as f32 / 8.0, INK));
            strata(f, x, &self.layers);
            self.slots[self.used.clone()].fill(INK);
            self.used = self.slots.len()..0;
        }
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
    fn long_upright_edges_move_to_whole_cells() {
        let (dark, line) = (crate::theme::tone(0, 0.1), crate::theme::tone(0, 0.9));
        // A line made of two halves in the middle of a field, six rows tall.
        let row = [
            Cell::solid(dark),
            compose('▌', dark, line),
            compose('▌', line, dark),
            Cell::solid(dark),
        ];
        let mut cells = row.repeat(6);
        straighten(&mut cells, 4);
        let straight = [dark, line, dark, dark].map(Cell::solid);
        assert_eq!(cells, straight.repeat(6));
        // Anything shorter keeps its detail.
        let mut cells = row.repeat(3);
        straighten(&mut cells, 4);
        assert_eq!(cells, row.repeat(3));
    }

    #[test]
    fn eight_dots_become_the_closest_glyph() {
        let (bright, dim) = (shade(0, 1.0), shade(1, 0.3));
        let cell = |lit: &[usize], ink: Ink, below: Ink| {
            let mut dots = [INK; 8];
            lit.iter().for_each(|&i| dots[i] = ink);
            gather(dots, below)
        };
        let shown = |cell: Cell| (cell.glyph, cell.ink, cell.paper);
        assert_eq!(shown(cell(&[4, 5, 6, 7], bright, INK)), ('▄', bright, INK));
        assert_eq!(shown(cell(&[6, 7], bright, dim)), ('▂', bright, dim));
        assert_eq!(shown(cell(&[2, 3], bright, dim)), ('━', bright, dim));
        // A single dot is never lost, and neither is a single gap's neighbour.
        assert_ne!(cell(&[3], bright, INK), Cell::solid(INK));
        assert_eq!(
            cell(&[0, 1, 2, 3, 4, 5, 6], bright, INK),
            Cell::solid(bright)
        );
        let top = cell(&[0, 1], bright, INK);
        assert_eq!((top.glyph, top.paper), ('▆', bright));
    }

    #[test]
    fn sparks_fly_fall_and_go_out() {
        let mut sparks = Sparks::default();
        sparks.burst((40.0, 20.0), 30, 20.0, 1.0);
        let mut frame = Frame::new(80, 24);
        sparks.fly(0.4, 9.0, 0.5);
        sparks.draw(&mut frame, |_| shade(0, 1.0));
        assert!(frame.occupied() > 8);
        (0..60).for_each(|_| sparks.fly(0.05, 9.0, 0.5));
        assert_eq!(sparks.each().count(), 0);
    }

    #[test]
    fn outlines_fit_the_same_glyph_as_full_samples() {
        for seed in 0..3_000_u32 {
            let (a, b) = (seed.wrapping_mul(2_654_435_761), seed.wrapping_mul(40_503));
            // Solid patches as well as noise, since outlines are mostly patches.
            let inside = match seed % 3 {
                0 => a,
                1 => u32::MAX << (a >> 27),
                _ => ((a >> 24) * 0x0101_0101) & !(b & 0xff),
            };
            let samples = std::array::from_fn(|i| [(inside >> i & 1) as f32]);
            let (glyph, [ink], [paper]) = fit(&samples);
            assert_eq!(fit_mask(inside), (glyph, ink, paper), "{inside:032b}");
        }
    }

    #[test]
    fn stamps_skip_ahead_without_missing_an_edge() {
        let star = [
            (0.0, -14.0),
            (3.0, -2.0),
            (16.0, 1.0),
            (2.0, 4.0),
            (-5.0, 15.0),
            (-2.0, 1.0),
        ];
        let shapes: [&dyn Fn(Point) -> f32; 3] = [
            &|p| polygon(p, &star),
            &|p| segment(p, (-20.0, -9.0), (18.0, 11.0)) - 0.4,
            &|p| slab(p, (3.0, 2.0), (11.0, 7.0), 2.0).max(-disc(p, (4.0, 2.0), 4.0)),
        ];
        for (w, h) in [(60, 20), (150, 40), (240, 70)] {
            for shape in shapes {
                let draw = |distance: &dyn Fn(Point) -> f32| {
                    let mut frame = Frame::new(w, h);
                    let view = View::of(&frame);
                    let area = (-30.0, -30.0, 30.0, 30.0);
                    stamp(&mut frame, &view, area, distance, |_| shade(0, 1.0));
                    frame
                };
                // A distance this small never lets it skip anything.
                let careful = draw(&|p| shape(p).clamp(-0.01, 0.01));
                assert!(draw(shape).same_cells(&careful));
            }
        }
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
