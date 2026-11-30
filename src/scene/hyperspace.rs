use std::f32::consts::TAU;

use crate::{terminal::Frame, theme::shade};

use super::{Rng, SceneFrame, hash};

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
    z: f32,
    light: f32,
}

struct Dust {
    x: i32,
    y: i32,
    lane: usize,
    light: f32,
    grain: u32,
}

pub struct Hyperspace {
    stars: Vec<Star>,
    dust: Vec<Dust>,
    grid: (i32, i32),
    rng: Rng,
    velocity: f32,
    travel: f32,
    center: (f32, f32),
}

impl Hyperspace {
    pub fn new(seed: u32) -> Self {
        Self {
            stars: Vec::new(),
            dust: Vec::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            velocity: 0.56,
            travel: 0.0,
            center: (0.58, 0.44),
        }
    }

    fn spawn(&mut self, arriving: bool) -> Star {
        let angle = self.rng.unit() * TAU;
        let (sy, cx) = angle.sin_cos();
        let radius = 0.42 + self.rng.unit().sqrt() * 2.7;
        Star {
            x: cx * radius,
            y: sy * radius * 0.85,
            z: if arriving {
                3.3 + self.rng.unit() * 1.4
            } else {
                0.75 + self.rng.unit() * 3.7
            },
            light: self.rng.unit(),
        }
    }

    fn nebula(&mut self, w: i32, h: i32) {
        if self.grid == (w, h) {
            return;
        }
        self.grid = (w, h);
        self.dust.clear();
        let scale = (w as f32 * 0.46).min(h as f32 * 1.22);
        let total = (w * h / 15).clamp(12, 1_250);
        let mut rng = Rng::new(0x3dd1_90c1);
        for i in 0..total {
            let r = 0.16 + rng.unit().powf(1.30) * 0.91;
            let angle = r * 7.55
                + (i % 2) as f32 * TAU * 0.5
                + (rng.unit() + rng.unit() - 1.0) * (0.63 + r * 0.73);
            let (sn, cs) = angle.sin_cos();
            let spread = rng.unit() + rng.unit() - 1.0;
            let x = cs * r * scale * 1.55;
            let y = sn * r * scale * 0.28 - x * 0.17 + spread * scale * 0.071;
            self.dust.push(Dust {
                x: x.round() as i32,
                y: y.round() as i32,
                lane: if i % 5 == 0 {
                    2
                } else if i % 3 == 0 {
                    1
                } else {
                    0
                },
                light: (0.12 + rng.unit() * 0.25) * (1.19 - r * 0.67),
                grain: rng.next(),
            });
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.nebula(f.w, f.h);
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let smooth = |x: f32| {
            let t = x.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let phase = (ctx.time + 3.0) % 22.0;
        let warp = smooth((phase - 15.6) / 2.9) * (1.0 - smooth((phase - 19.0) / 3.0));
        let target =
            0.42 + intensity * 0.48 + warp * 2.1 + ctx.audio.bass * 1.25 + ctx.audio.beat * 0.91;
        self.velocity += (target - self.velocity) * (ctx.dt * 3.6).min(1.0);
        self.travel = (self.travel + self.velocity * ctx.dt * 0.38) % TAU;
        let desired = ctx.mouse.map_or(
            (
                0.57 + (ctx.time * 0.19).sin() * 0.022,
                0.44 + (ctx.time * 0.12).cos() * 0.016,
            ),
            |(x, y)| {
                (
                    0.40 + 0.32 * x as f32 / f.w as f32,
                    0.30 + 0.35 * y as f32 / f.h as f32,
                )
            },
        );
        let ease = (ctx.dt * 2.1).min(1.0);
        self.center.0 += (desired.0 - self.center.0) * ease;
        self.center.1 += (desired.1 - self.center.1) * ease;
        let (cx, cy) = (f.w as f32 * self.center.0, f.h as f32 * self.center.1);
        let zoom = (f.w as f32 * 0.66).min(f.h as f32 * 1.64);
        let radius = zoom * (0.246 + ctx.audio.bass * 0.024 + warp * 0.035);
        let lens = f.w >= 36 && f.h >= 13;
        let (sx, sy) = (cx.round() as i32, cy.round() as i32);
        let dot = if ctx.config.ascii { '.' } else { '·' };
        for dust in &self.dust {
            let thick = dust.grain & 7 == 0;
            f.put(
                sx + dust.x,
                sy + dust.y,
                if thick && !ctx.config.ascii {
                    '⠄'
                } else {
                    dot
                },
                shade(dust.lane, dust.light + ctx.audio.mids * 0.17),
            );
        }

        if lens {
            // The disk subtends a wider band next to the approaching limb. Clear
            // far dust from the interior before laying down the luminous rim.
            let reach = (radius * 1.83).ceil() as i32;
            let height = (radius * 0.84).ceil() as i32;
            for y in -height..=height {
                for x in -reach..=reach {
                    let xx = x as f32 / radius;
                    let yy = (y as f32 + x as f32 * 0.13) / (radius * 0.39);
                    let norm = xx * xx + yy * yy;
                    if norm < 0.88 {
                        f.put(sx + x, sy + y, ' ', 0);
                    } else if norm < 2.95 {
                        let grain = hash((x + reach) as u32 * 1973 + (y + height) as u32 * 4409);
                        let near = (0.60 + yy * 0.32 - xx * 0.18).clamp(0.0, 1.0);
                        let opacity = (1.0 - (norm - 1.10).abs() * 0.54).max(0.0) * near;
                        if (grain % 31) as f32 / 31.0 < opacity * 0.70 {
                            let ink = shade(if yy > 0.0 { 0 } else { 1 }, 0.14 + opacity * 0.43);
                            f.put(sx + x, sy + y, dot, ink);
                        }
                    }
                }
            }
            let circles = ((radius * 8.0).round() as usize).max(42);
            for index in 0..circles {
                let t = index as f32 / circles as f32 * TAU;
                let (sn, cs) = t.sin_cos();
                let flow = (t * 2.0 - self.travel * 1.3).sin().max(0.0);
                let near = 0.48 + sn * 0.31 + flow * 0.25;
                for layer in [1.63, 1.31, 1.0] {
                    let x = cs * radius * layer;
                    let y = sn * radius * layer * 0.39 - x * 0.13;
                    let rim = layer == 1.0;
                    let ch = if ctx.config.ascii {
                        if rim { '-' } else { '.' }
                    } else if rim && near > 0.54 {
                        if sn.abs() > 0.5 { '─' } else { '⠂' }
                    } else {
                        '·'
                    };
                    f.put(
                        (cx + x).round() as i32,
                        (cy + y).round() as i32,
                        ch,
                        shade(if rim { 2 } else { 1 }, near * if rim { 1.0 } else { 0.43 }),
                    );
                }
            }
        }

        let count = ((f.w * f.h) as f32 * 0.06).sqrt() * (8.0 + ctx.audio.beat * 3.4);
        let count = (count as usize).clamp(12, 275);
        while self.stars.len() < count {
            let star = self.spawn(false);
            self.stars.push(star);
        }
        for index in 0..count {
            let mut star = self.stars[index];
            star.z -= self.velocity * ctx.dt;
            if star.z < 0.31 {
                self.stars[index] = self.spawn(true);
                continue;
            }
            self.stars[index] = star;
            let side = if index & 1 == 0 { 1.0 } else { -1.0 };
            let project = |z: f32| {
                let curvature = side * (0.16 + warp * 0.14) / z + self.travel * 0.22;
                let (sn, cs) = curvature.sin_cos();
                let dx = (star.x * cs - star.y * sn) * zoom / z;
                let dy = (star.x * sn + star.y * cs) * zoom * 0.48 / z;
                (cx + dx, cy + dy)
            };
            let (x, y) = project(star.z);
            if x < 0.0 || y < 0.0 || x >= f.w as f32 || y >= f.h as f32 {
                if star.z < 1.4 {
                    self.stars[index] = self.spawn(true);
                }
                continue;
            }
            if lens && star.z > 2.35 {
                let dx = (x - cx) / radius;
                let dy = (y - cy + (x - cx) * 0.13) / (radius * 0.39);
                if dx * dx + dy * dy < 0.83 {
                    continue;
                }
            }
            let depth = (1.0 - star.z / 4.6).clamp(0.0, 1.0);
            let lane = if star.light > 0.78 {
                2
            } else if star.light > 0.33 {
                3
            } else {
                1
            };
            let light = 0.19 + depth * 0.43 + star.light * 0.25 + ctx.audio.treble * 0.22;
            let trail = (0.10 + warp * 0.74 + ctx.audio.beat * 0.34) * depth;
            let (tx, ty) = project(star.z + trail);
            let (dx, dy) = (x - tx, y - ty);
            let steps = dx.abs().max(dy.abs()).round().min(13.0) as i32;
            let stroke = if dy.abs() < dx.abs() * 0.30 {
                if ctx.config.ascii { '-' } else { '─' }
            } else if dx.abs() < dy.abs() * 0.48 {
                '|'
            } else if dx.is_sign_positive() == dy.is_sign_positive() {
                '\\'
            } else {
                '/'
            };
            for point in (1..=steps).rev() {
                let t = point as f32 / (steps + 1) as f32;
                f.put(
                    (x - dx * t).round() as i32,
                    (y - dy * t).round() as i32,
                    if t > 0.66 { dot } else { stroke },
                    shade(lane, light * (0.55 - t * 0.28)),
                );
            }
            let key = hash(index as u32);
            let glyph = if light > 0.72 && key.is_multiple_of(5) && !ctx.config.ascii {
                '✦'
            } else if light > 0.59 {
                '+'
            } else {
                dot
            };
            f.put(
                x.round() as i32,
                y.round() as i32,
                glyph,
                shade(lane, light),
            );
        }
    }
}
