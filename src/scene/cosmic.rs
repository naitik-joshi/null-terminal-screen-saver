use std::f32::consts::TAU;

use super::{Rng, SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{INK, shade},
};

const ASPECT: f32 = 1.94;
const POINTS: usize = 256;

type Point = (f32, f32);

struct SkyPoint {
    x: f32,
    y: f32,
    light: f32,
}

struct Dust {
    x: f32,
    z: f32,
    height: f32,
    radius: f32,
    lane: usize,
    light: f32,
}

#[derive(Clone, Copy, Default)]
struct Cluster {
    dots: u8,
    ink: u8,
}

pub struct Cosmos {
    circle: [Point; POINTS],
    sky: [SkyPoint; 144],
    camera: Point,
    orbit_time: f32,
    spin: f32,
    accretion: f32,
    galaxy: Vec<Dust>,
    canvas: Vec<Cluster>,
}

#[derive(Clone, Copy)]
struct View {
    center: Point,
    size: f32,
    tilt: f32,
    slant: f32,
}

impl View {
    fn project(self, x: f32, z: f32) -> Point {
        let x = x * self.size;
        (
            self.center.0 + x,
            self.center.1 + z * self.size * self.tilt + x * self.slant,
        )
    }
}

impl Cosmos {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mut galaxy = Vec::with_capacity(2600);
        for i in 0..2600 {
            let key = rng.next();
            let nucleus = i % 8 < 2;
            let radius = if nucleus {
                rng.unit().powf(1.7) * 0.24
            } else {
                0.14 + rng.unit().sqrt() * 0.86
            };
            let spread = rng.unit() + rng.unit() + rng.unit() - 1.5;
            let arm = (i % 3) as f32 * TAU / 3.0;
            let angle = if nucleus {
                rng.unit() * TAU
            } else {
                arm + (0.20 + radius).ln() * 4.1 + spread * (0.15 + radius * 0.22)
            };
            let (z, x) = angle.sin_cos();
            let lane = if nucleus {
                if radius < 0.10 { 4 } else { 0 }
            } else if key & 15 < 4 {
                2
            } else if radius < 0.45 {
                1
            } else {
                3
            };
            let light = if nucleus {
                0.43 + rng.unit() * 0.52
            } else {
                (0.26 + rng.unit() * 0.57) * (1.08 - radius * 0.42)
            };
            galaxy.push(Dust {
                x: x * radius,
                z: z * radius,
                radius,
                lane,
                light,
                height: spread * if nucleus { 0.042 } else { 0.022 },
            });
        }
        Self {
            circle: std::array::from_fn(|i| {
                let (s, c) = (i as f32 * TAU / POINTS as f32).sin_cos();
                (c, s)
            }),
            sky: std::array::from_fn(|_| SkyPoint {
                x: rng.unit(),
                y: rng.unit(),
                light: rng.unit(),
            }),
            camera: (0.0, 0.0),
            orbit_time: 0.0,
            spin: 0.0,
            accretion: 0.0,
            galaxy,
            canvas: Vec::new(),
        }
    }

    fn background(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let target = ctx.mouse.map_or((0.0, 0.0), |(x, y)| {
            (x as f32 / f.w as f32 - 0.5, y as f32 / f.h as f32 - 0.5)
        });
        let follow = (ctx.dt * 2.6).min(1.0);
        self.camera.0 += (target.0 - self.camera.0) * follow;
        self.camera.1 += (target.1 - self.camera.1) * follow;
        let count = ((f.w * f.h) / 47).max(8) as usize;
        for (i, star) in self.sky.iter().take(count).enumerate() {
            let x = (star.x * f.w as f32 - self.camera.0 * 4.5) as i32;
            let y = (star.y * f.h as f32 - self.camera.1 * 1.8) as i32;
            let color = shade(if i % 5 == 0 { 4 } else { 3 }, 0.10 + star.light * 0.26);
            let glyph = if !ctx.config.ascii && i % 7 == 0 && star.light > 0.73 {
                '✦'
            } else if ctx.config.ascii {
                '.'
            } else {
                '·'
            };
            f.put(x, y, glyph, color);
        }
    }

    pub fn orbit(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.background(f, ctx);
        self.orbit_time += ctx.dt * (0.67 + ctx.audio.bass * 0.27);
        let view = View {
            center: (
                f.w as f32 * 0.50 + self.camera.0 * 3.4,
                f.h as f32 * 0.47 + self.camera.1,
            ),
            size: (f.w as f32 * 0.46).min(f.h as f32 * 1.62),
            tilt: 0.245 + self.camera.1 * 0.19,
            slant: -0.086 + self.camera.0 * 0.14,
        };
        let unit = (f.h as f32 / 34.0).clamp(0.55, 2.4);
        let dot = if ctx.config.ascii { '.' } else { '·' };
        let radii = [0.24, 0.36, 0.50, 0.63, 0.79, 0.94];
        let phase = [0.80, 3.93, 6.0, 2.59, 0.43, 3.30];
        let sizes = [0.74, 1.17, 1.40, 0.95, 2.24, 1.38];
        let lanes = [3, 2, 1, 2, 0, 3];
        let mut bodies = [((0.0, 0.0), 0.0); 6];
        for (i, radius) in radii.into_iter().enumerate() {
            let stride = if i < 2 { 6 } else { 4 };
            for (j, &(a, b)) in self.circle.iter().enumerate().step_by(stride) {
                let p = view.project(a * radius, b * radius);
                let pulse = (j as f32 / POINTS as f32 - self.orbit_time * 0.12).rem_euclid(1.0);
                let shine = (1.0 - (pulse - 0.5).abs() * 8.0).max(0.0);
                put(
                    f,
                    p,
                    dot,
                    shade(
                        if shine > 0.55 { lanes[i] } else { 3 },
                        0.19 + (b + 1.0) * 0.068 + shine * ctx.audio.beat * 0.39,
                    ),
                );
            }
            let angle = phase[i] + self.orbit_time * (0.50 / (radius + 0.32));
            let (z, x) = angle.sin_cos();
            bodies[i] = (view.project(x * radius, z * radius), z);
        }
        for near in [false, true] {
            if near {
                let glory = (unit * (3.6 + ctx.audio.beat * 0.72)).min(f.h as f32 * 0.16);
                for (i, &(x, y)) in self.circle.iter().enumerate().step_by(7) {
                    let jitter = (hash(i as u32) % 7) as f32 * 0.078;
                    put(
                        f,
                        (
                            view.center.0 + x * glory * (ASPECT + 0.48 + jitter),
                            view.center.1 + y * glory * (1.23 + jitter),
                        ),
                        dot,
                        shade(0, 0.24 + jitter * 0.38 + ctx.audio.energy * 0.28),
                    );
                }
                sphere(f, view.center, glory, 0, (0.0, 0.0), true, ctx);
            }
            for (i, (p, depth)) in bodies.into_iter().enumerate() {
                if (depth >= 0.0) != near {
                    continue;
                }
                let radius = sizes[i] * unit * (1.0 + 0.09 * depth);
                if i == 4 {
                    self.rings(f, p, radius, false, ctx.config.ascii);
                }
                let dx = view.center.0 - p.0;
                let dy = (view.center.1 - p.1) * ASPECT;
                let d = dx.hypot(dy).max(1.0);
                sphere(f, p, radius, lanes[i], (dx / d, dy / d), false, ctx);
                if i == 4 {
                    self.rings(f, p, radius, true, ctx.config.ascii);
                }
                if matches!(i, 2 | 4 | 5) {
                    let (s, c) = (self.orbit_time * 3.0 + i as f32 * 2.2).sin_cos();
                    let moon = (
                        p.0 + c * (radius * ASPECT + 2.4 * unit),
                        p.1 + s * (radius * 0.86 + unit),
                    );
                    if s >= 0.0 || (c.abs() > 0.8 && s < 0.0) {
                        put(
                            f,
                            moon,
                            if ctx.config.ascii { '.' } else { '•' },
                            shade(4, 0.43 + 0.24 * (s + 1.0)),
                        );
                    }
                }
            }
        }
    }

    pub fn galaxy(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.background(f, ctx);
        let size = (f.w as f32 * 0.47).min(f.h as f32 * 1.39);
        let view = View {
            center: (
                f.w as f32 * 0.50 + self.camera.0 * 8.0,
                f.h as f32 * 0.47 + self.camera.1 * 2.0,
            ),
            size,
            tilt: 0.294 + self.camera.1 * 0.23,
            slant: -0.103 + self.camera.0 * 0.19,
        };
        self.spin = (self.spin + ctx.dt * (0.108 + ctx.audio.bass * 0.11)) % TAU;
        let (sin, cos) = self.spin.sin_cos();
        let w = f.w;
        let h = f.h;
        self.canvas.resize((w * h) as usize, Cluster::default());
        self.canvas.fill(Cluster::default());
        let count = ((w * h) as usize / 2).clamp(145, self.galaxy.len());
        let surge = ctx.audio.mids.sqrt() * 0.27 + ctx.audio.beat * 0.21;
        let wave = (ctx.time * 0.39).fract() * 1.3;
        for dust in self.galaxy.iter().take(count) {
            let x = dust.x * cos - dust.z * sin;
            let z = dust.z * cos + dust.x * sin;
            let (cx, cy) = view.project(x, z);
            let y = cy + dust.height * size;
            let pulse = (1.0 - (dust.radius - wave).abs() * 4.7).max(0.0);
            let glow = (dust.light * (1.15 + z * 0.28) + pulse * surge).clamp(0.0, 1.0);
            dot(&mut self.canvas, (w, h), (cx, y), dust.lane, glow);
            if dust.light > 0.54 {
                dot(
                    &mut self.canvas,
                    (w, h),
                    (cx + 0.35, y + 0.16),
                    dust.lane,
                    glow * 0.82,
                );
            }
        }
        paint(f, &self.canvas, ctx.config.ascii);
        let core = (f.h as f32 * 0.076).clamp(0.50, 4.0);
        for a in -7_i32..=7 {
            let u = a as f32 / 7.0;
            let glow = (1.0 - u.abs()).powi(2);
            put(
                f,
                (
                    view.center.0 + u * core * 2.2,
                    view.center.1 - u * core * 0.37,
                ),
                if glow > 0.65 && !ctx.config.ascii {
                    '▒'
                } else {
                    '+'
                },
                shade(4, 0.29 + glow * 0.70 + ctx.audio.beat * 0.12),
            );
        }
    }

    pub fn singularity(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.background(f, ctx);
        let (w, h) = (f.w, f.h);
        let center = (
            w as f32 * 0.52 + self.camera.0 * 8.0,
            h as f32 * 0.46 + self.camera.1 * 2.1,
        );
        let radius = (h as f32 * 0.192).min(w as f32 * 0.091).max(0.65);
        let width = radius * ASPECT;
        let slant = -0.107 + self.camera.0 * 0.25;
        let tilt = 0.126 + self.camera.1 * 0.12;
        let strength = ctx.audio.bass.sqrt() * 0.26 + ctx.audio.beat * 0.47;
        self.accretion = (self.accretion + ctx.dt * (0.62 + strength * 1.42)) % TAU;
        self.canvas.resize((w * h) as usize, Cluster::default());
        self.canvas.fill(Cluster::default());

        for row in (center.1 - radius).ceil() as i32..=(center.1 + radius).floor() as i32 {
            let ny = (row as f32 - center.1) / radius;
            let half = (width * (1.0 - ny * ny).max(0.0).sqrt()).round() as i32;
            f.erase(center.0.round() as i32 - half, row, half * 2 + 1, 1);
        }
        let disk_width = (w as f32 * 0.47).min(width * 3.8);
        for (i, &(x, y)) in self.circle.iter().enumerate() {
            let near = y > 0.0;
            let phase = i as f32 / POINTS as f32 * TAU;
            let swirl = (phase * 3.0 - self.accretion * 2.0).sin();
            for (layer, scale) in [1.18, 1.44, 1.73, 2.06, 2.48, 2.96, 3.55]
                .into_iter()
                .enumerate()
            {
                let spread = (scale * width).min(disk_width);
                let dx = x * spread;
                let dy = dx * slant + y * radius * tilt * scale + swirl * strength * radius * 0.11;
                let occluded = !near && (dx / width).powi(2) + (dy / radius).powi(2) < 1.08;
                if occluded || (layer >= 3 && (i + layer) % 3 == 0) {
                    continue;
                }
                let fade = (1.0 - layer as f32 * 0.103) * (0.82 + swirl * 0.16);
                let light = (0.34 + fade * 0.50) * if near { 1.0 } else { 0.62 };
                let lane = if layer == 0 {
                    4
                } else if layer < 4 {
                    0
                } else {
                    2
                };
                dot(
                    &mut self.canvas,
                    (w, h),
                    (center.0 + dx, center.1 + dy),
                    lane,
                    light + strength * 0.18,
                );
            }
            // The luminous far limb bends over the shadow. The lower arc falls off more quickly.
            let n = y.abs();
            let offset = (phase * 2.0 + self.accretion).cos();
            for lane_id in 0..3 {
                let arc = 1.02 + lane_id as f32 * 0.125;
                let dx = x * width * arc;
                let dy = y * radius * arc + dx * slant * 0.37;
                if !near || lane_id == 0 || n < 0.6 {
                    let glow = (0.53 + n * 0.25 + offset * 0.07 + strength * 0.16)
                        * (1.0 - lane_id as f32 * 0.24)
                        * if near { 0.72 } else { 1.0 };
                    dot(
                        &mut self.canvas,
                        (w, h),
                        (center.0 + dx, center.1 + dy),
                        if lane_id == 0 {
                            4
                        } else if lane_id == 1 {
                            0
                        } else {
                            2
                        },
                        glow,
                    );
                }
            }
        }
        for i in 0..84 {
            let key = hash((i + 411) as u32);
            let distance = 1.21 + (key >> 19) as f32 / 8192.0 * 2.75;
            let angle = self.accretion * (0.84 / distance) + (key & 1023) as f32 / 1024.0 * TAU;
            let (sin, cos) = angle.sin_cos();
            let dx = cos * (width * distance).min(disk_width);
            let dy = dx * slant
                + sin * tilt * radius * distance
                + (((key >> 11) & 7) as f32 - 3.5) * 0.42;
            if sin >= 0.0 || (dx / width).powi(2) + (dy / radius).powi(2) >= 1.1 {
                dot(
                    &mut self.canvas,
                    (w, h),
                    (center.0 + dx, center.1 + dy),
                    if i % 4 == 0 { 4 } else { 2 },
                    0.33 + 0.29 / distance + strength * 0.31,
                );
            }
        }
        paint(f, &self.canvas, ctx.config.ascii);
        // The inner caustic has a continuous bright spine under the surrounding dust.
        let filament = if ctx.config.ascii { '-' } else { '─' };
        for dx in -(width * 1.24) as i32..=(width * 1.24) as i32 {
            let x = dx as f32 / (width * 1.24);
            let upper = -radius * 1.07 * (1.0 - x * x).max(0.0).sqrt();
            let offset = dx as f32 * slant * 0.39;
            let shimmer = (x * 7.0 - self.accretion).cos() * 0.065;
            if x.abs() < 0.94 {
                put(
                    f,
                    (center.0 + dx as f32, center.1 + upper + offset),
                    if x.abs() > 0.61 { '·' } else { filament },
                    shade(4, 0.70 + shimmer + strength * 0.20),
                );
            }
            put(
                f,
                (
                    center.0 + dx as f32,
                    center.1 + dx as f32 * slant + radius * (0.24 - x * x * 0.12),
                ),
                filament,
                shade(0, 0.82 + shimmer + strength * 0.17),
            );
        }
    }

    fn rings(&self, f: &mut Frame, p: Point, radius: f32, near: bool, ascii: bool) {
        for &(x, y) in self.circle.iter().step_by(4) {
            if (y >= 0.0) != near {
                continue;
            }
            for (scale, light) in [(2.64, 0.72), (3.27, 0.42)] {
                let px = x * radius * scale;
                let py = y * radius * scale * 0.18 - px * 0.19;
                put(
                    f,
                    (p.0 + px, p.1 + py),
                    if ascii {
                        '-'
                    } else if x.abs() < 0.8 {
                        '─'
                    } else {
                        '·'
                    },
                    shade(4, light * if near { 1.0 } else { 0.55 }),
                );
            }
        }
    }
}

fn sphere(
    f: &mut Frame,
    center: Point,
    radius: f32,
    lane: usize,
    light: Point,
    sun: bool,
    ctx: &SceneFrame<'_>,
) {
    let half_width = radius * ASPECT;
    let xmin = (center.0 - half_width).floor() as i32;
    let xmax = (center.0 + half_width).ceil() as i32;
    let ymin = (center.1 - radius).floor() as i32;
    let ymax = (center.1 + radius).ceil() as i32;
    for y in ymin..=ymax {
        for x in xmin..=xmax {
            let nx = (x as f32 - center.0) / half_width;
            let pigment = |offset: f32| {
                let ny = (y as f32 + offset - center.1) / radius;
                let squared = nx * nx + ny * ny;
                if squared >= 1.0 {
                    return INK;
                }
                let nz = (1.0 - squared).sqrt();
                if sun {
                    let texture = (nx * 9.3 + ny * 6.1 + ctx.time * 0.69).sin() * 0.07;
                    let tone = if nz > 0.72 {
                        4
                    } else if nz > 0.37 {
                        0
                    } else {
                        2
                    };
                    return shade(tone, 0.45 + nz * 0.47 + texture + ctx.audio.energy * 0.21);
                }
                let diffuse = (nx * light.0 * 0.78 + ny * light.1 * 0.78 + nz * 0.46).max(0.0);
                let band = if lane == 0 {
                    0.10 * (ny * 17.0 + nx * 4.0).cos()
                } else {
                    0.0
                };
                shade(
                    lane,
                    0.16 + diffuse * 0.66 + nz * 0.06 + band + ctx.audio.mids * 0.21,
                )
            };
            let up = pigment(-0.25);
            let down = pigment(0.25);
            if up == INK && down == INK {
                continue;
            }
            if ctx.config.ascii {
                f.put(
                    x,
                    y,
                    if sun {
                        '@'
                    } else if up > INK && down > INK {
                        'O'
                    } else {
                        '.'
                    },
                    up.max(down),
                );
            } else {
                f.halves(x, y, up, down);
            }
        }
    }
}

fn put(f: &mut Frame, p: Point, glyph: char, ink: u8) {
    f.put(p.0.round() as i32, p.1.round() as i32, glyph, ink);
}

fn dot(canvas: &mut [Cluster], (w, h): (i32, i32), (x, y): Point, lane: usize, light: f32) {
    let a = ((x + 0.5) * 2.0).floor() as i32;
    let b = ((y + 0.5) * 4.0).floor() as i32;
    if a < 0 || b < 0 || a >= w * 2 || b >= h * 4 {
        return;
    }
    let cell = &mut canvas[((b / 4) * w + a / 2) as usize];
    const DOTS: [[u8; 4]; 2] = [[1, 2, 4, 64], [8, 16, 32, 128]];
    cell.dots |= DOTS[(a & 1) as usize][(b & 3) as usize];
    let ink = shade(lane, light);
    if cell.ink == INK || (ink - 1) % 12 > (cell.ink - 1) % 12 {
        cell.ink = ink;
    }
}

fn paint(f: &mut Frame, canvas: &[Cluster], ascii: bool) {
    let width = f.w;
    for (index, cluster) in canvas.iter().enumerate().filter(|(_, cell)| cell.dots != 0) {
        let x = index as i32 % width;
        let y = index as i32 / width;
        let glyph = if ascii {
            match cluster.dots.count_ones() {
                1 => '.',
                2 => ':',
                3..=5 => '+',
                _ => '*',
            }
        } else {
            char::from_u32(0x2800 + u32::from(cluster.dots)).unwrap_or('·')
        };
        f.put(x, y, glyph, cluster.ink);
    }
}
