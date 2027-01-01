use std::f32::consts::TAU;

use super::{Rng, SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{INK, Ink, shade},
};

const ASPECT: f32 = 1.94;
const POINTS: usize = 256;

type Point = (f32, f32);

struct SkyPoint {
    x: f32,
    y: f32,
    light: f32,
}

pub struct Cosmos {
    circle: [Point; POINTS],
    sky: [SkyPoint; 896],
    belt: [(Point, f32); 220],
    nebula: Vec<(i32, i32, Ink)>,
    nebula_grid: (i32, i32),
    camera: Point,
    orbit_time: f32,

    hole: super::singularity::Singularity,
    galaxy: super::galaxy::Galaxy,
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
            belt: std::array::from_fn(|_| {
                let (s, c) = (rng.unit() * TAU).sin_cos();
                let radius = 0.67 + (rng.unit() + rng.unit() - 1.0) * 0.06;
                ((c * radius, s * radius), rng.unit())
            }),
            nebula: Vec::new(),
            nebula_grid: (0, 0),
            camera: (0.0, 0.0),
            orbit_time: 0.0,

            hole: Default::default(),
            galaxy: Default::default(),
        }
    }

    fn background(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let target = ctx.mouse.map_or((0.0, 0.0), |(x, y)| {
            (x as f32 / f.w as f32 - 0.5, y as f32 / f.h as f32 - 0.5)
        });
        let follow = (ctx.dt * 2.6).min(1.0);
        self.camera.0 += (target.0 - self.camera.0) * follow;
        self.camera.1 += (target.1 - self.camera.1) * follow;
        let count = ((f.w * f.h) / 18).max(8) as usize;
        for (i, star) in self.sky.iter().take(count).enumerate() {
            let depth = star.light.powi(3);
            let x = (star.x * f.w as f32 - self.camera.0 * (0.8 + depth * 7.0)) as i32;
            let y = (star.y * f.h as f32 - self.camera.1 * (0.5 + depth * 3.0)) as i32;
            let color = shade(if i % 5 == 0 { 4 } else { 3 }, 0.105 + depth * 0.49);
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
        if self.nebula_grid != (f.w, f.h) {
            self.nebula_grid = (f.w, f.h);
            self.nebula.clear();
            for y in 0..f.h {
                for x in 0..f.w {
                    let u = x as f32 / f.w as f32;
                    let v = y as f32 / f.h as f32;
                    let cloud = (1.0
                        - ((v - 0.22 - u * 0.45 - (u * 9.6).sin() * 0.09) * 7.0).abs())
                    .max(0.0);
                    let grain = hash((x + y * 431) as u32) % 256;
                    if (grain as f32) < cloud * 83.0 {
                        self.nebula
                            .push((x, y, shade(if u < 0.48 { 0 } else { 3 }, cloud * 0.13)));
                    }
                }
            }
        }
        for &(x, y, ink) in &self.nebula {
            f.put(x, y, if ctx.config.ascii { '.' } else { '░' }, ink);
        }
        self.background(f, ctx);
        self.orbit_time += ctx.dt * (0.67 + ctx.audio.bass * 0.27);
        let view = View {
            center: (
                f.w as f32 * 0.50 + self.camera.0 * 3.4,
                f.h as f32 * 0.47 + self.camera.1,
            ),
            size: (f.w as f32 * 0.495).min(f.h as f32 * 2.10),
            tilt: 0.214 + self.camera.1 * 0.19,
            slant: -0.086 + self.camera.0 * 0.14,
        };
        let unit = (f.h as f32 / 34.0).clamp(0.55, 2.4);
        let dot = if ctx.config.ascii { '.' } else { '·' };
        let radii = [0.24, 0.36, 0.50, 0.63, 0.79, 0.94];
        let phase = [0.80, 3.93, 6.0, 2.59, 0.43, 3.30];
        let sizes = [0.85, 1.42, 1.88, 1.14, 2.94, 1.74];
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
        let mut order = [0, 1, 2, 3, 4, 5];
        order.sort_unstable_by(|&i, &j| bodies[i].1.total_cmp(&bodies[j].1));
        let (bs, bc) = (self.orbit_time * 0.13).sin_cos();
        for near in [false, true] {
            for &((x, z), grain) in &self.belt {
                let depth = z * bc + x * bs;
                if (depth >= 0.0) != near {
                    continue;
                }
                let mut p = view.project(x * bc - z * bs, depth);
                p.1 += (grain - 0.5) * unit * 1.7;
                let glyph = if near && grain > 0.82 && !ctx.config.ascii {
                    '•'
                } else {
                    dot
                };
                put(
                    f,
                    p,
                    glyph,
                    shade(
                        if grain > 0.76 { 2 } else { 3 },
                        0.22 + grain * 0.32 + depth * 0.18,
                    ),
                );
            }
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
            for i in order {
                let (p, depth) = bodies[i];
                if (depth >= 0.0) != near {
                    continue;
                }
                let radius = sizes[i] * unit * (1.0 + 0.16 * depth);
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
        self.galaxy.draw(f, ctx, self.camera);
        for (i, star) in self.sky.iter().take(28).enumerate() {
            if star.light > 0.44 {
                let p = (
                    star.x * f.w as f32 - self.camera.0 * 6.0,
                    star.y * f.h as f32 - self.camera.1 * 3.4,
                );
                put(
                    f,
                    p,
                    if ctx.config.ascii {
                        '+'
                    } else if i % 5 == 0 {
                        '✦'
                    } else {
                        '·'
                    },
                    shade(4, 0.35 + star.light * 0.48),
                );
            }
        }
    }

    pub fn singularity(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.hole.draw(
            f,
            ctx,
            self.sky.iter().map(|star| (star.x, star.y, star.light)),
        );
    }

    fn rings(&self, f: &mut Frame, p: Point, radius: f32, near: bool, ascii: bool) {
        let extent = radius * 3.7;
        for x in (p.0 - extent).floor() as i32..=(p.0 + extent).ceil() as i32 {
            let u = (x as f32 - p.0) / extent;
            for sy in
                ((p.1 - extent * 0.45) * 2.0) as i32..=((p.1 + extent * 0.45) * 2.0).ceil() as i32
            {
                let v = (sy as f32 * 0.5 - p.1 + u * extent * 0.19) / (extent * 0.18);
                let r = u * u + v * v;
                if (v >= 0.0) != near || !(0.55..=1.0).contains(&r) {
                    continue;
                }
                let tone = if r > 0.84 {
                    0.39
                } else if r > 0.76 {
                    0.20
                } else {
                    0.70
                };
                let ink = shade(4, tone * if near { 1.0 } else { 0.62 });
                if ascii {
                    f.put(x, sy / 2, '-', ink);
                } else {
                    f.half(x, sy, ink);
                }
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
                // Longitude follows the curved surface. Broad features survive
                // at small sizes, and the day/night boundary follows the star.
                let lon = nx.atan2(nz) + ctx.time * 0.21;
                let jet = (ny * 13.0 + (lon * 2.0).sin() * 0.9).sin();
                let cloud = (lon * 3.0 + ny * 5.1 + (ny * 9.0 - lon).cos()).sin();
                let (surface, relief) = match lane {
                    0 => (if jet > 0.70 { 4 } else { 0 }, jet * 0.12),
                    1 => (
                        if cloud > 0.64 {
                            4
                        } else if cloud < -0.30 {
                            3
                        } else {
                            1
                        },
                        cloud * 0.075,
                    ),
                    _ => (lane, (jet * 0.38 + cloud * 0.62) * 0.13),
                };
                let limb = (1.0 - nz).powi(3) * diffuse;
                shade(
                    surface,
                    0.115
                        + (0.77 + relief) * diffuse
                        + nz * 0.055
                        + limb * 0.25
                        + ctx.audio.mids * 0.12,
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

fn put(f: &mut Frame, p: Point, glyph: char, ink: Ink) {
    f.put(p.0.round() as i32, p.1.round() as i32, glyph, ink);
}
