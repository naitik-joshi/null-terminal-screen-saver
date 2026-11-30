use std::f32::consts::TAU;

use crate::{config::Palette, terminal::Frame, theme::shade};

use super::{Rng, SceneFrame, hash};

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
    z: f32,
    light: f32,
}

pub struct Hyperspace {
    stars: Vec<Star>,
    rng: Rng,
    center: (f32, f32),
    velocity: f32,
}

impl Hyperspace {
    pub fn new(seed: u32) -> Self {
        Self {
            stars: Vec::new(),
            rng: Rng::new(seed),
            center: (0.58, 0.43),
            velocity: 0.45,
        }
    }

    fn spawn(&mut self, arriving: bool) -> Star {
        let angle = self.rng.unit() * TAU;
        let (vertical, horizontal) = angle.sin_cos();
        let radius = 0.32 + self.rng.unit().sqrt() * 2.4;
        Star {
            x: horizontal * radius,
            y: vertical * radius * (0.68 + horizontal.abs() * 0.12),
            z: if arriving {
                2.7 + self.rng.unit() * 1.3
            } else {
                0.45 + self.rng.unit() * 3.50
            },
            light: self.rng.unit(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let count = ((f.w * f.h) as f32 * (0.047 + intensity * 0.021)).sqrt() * 11.0;
        let count = (count.round() as usize).clamp(12, 375);
        while self.stars.len() < count {
            let star = self.spawn(false);
            self.stars.push(star);
        }
        let smooth = |x: f32| {
            let t = x.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let phase = ctx.time % 19.0;
        let warp = smooth((phase - 13.0) / 2.2) * (1.0 - smooth((phase - 16.1) / 2.9));
        let target =
            0.39 + intensity * 0.42 + warp * 1.33 + ctx.audio.bass * 0.80 + ctx.audio.beat * 0.46;
        self.velocity += (target - self.velocity) * (ctx.dt * 3.5).min(1.0);
        let desired = ctx
            .mouse
            .map_or((0.57 + (ctx.time * 0.17).sin() * 0.022, 0.43), |(x, y)| {
                (
                    0.38 + 0.32 * x as f32 / f.w as f32,
                    0.30 + 0.32 * y as f32 / f.h as f32,
                )
            });
        let ease = (ctx.dt * 2.3).min(1.0);
        self.center.0 += (desired.0 - self.center.0) * ease;
        self.center.1 += (desired.1 - self.center.1) * ease;
        let (cx, cy) = (f.w as f32 * self.center.0, f.h as f32 * self.center.1);
        let zoom = (f.w as f32 * 0.63).min(f.h as f32 * 1.5);

        // Distant dust makes an inclined band behind the vanishing point.
        let dot = if ctx.config.ascii { '.' } else { '·' };
        for index in 0..(f.w / 2).max(1) {
            let key = hash(index as u32 ^ 0x9cac_a46f);
            let x = (key % f.w as u32) as i32;
            let row = cy + (x as f32 - cx) * 0.12 + ((key >> 9) % 17) as f32 - 8.0;
            f.put(x, row as i32, dot, shade(3, 0.08 + (key & 3) as f32 * 0.03));
        }

        for index in 0..count {
            let mut star = self.stars[index];
            star.z -= self.velocity * ctx.dt;
            if star.z < 0.25 {
                self.stars[index] = self.spawn(true);
                continue;
            }
            self.stars[index] = star;
            let project = |z: f32| (cx + star.x * zoom / z, cy + star.y * zoom * 0.51 / z);
            let (x, y) = project(star.z);
            if x < 0.0 || y < 0.0 || x >= f.w as f32 || y >= f.h as f32 {
                if star.z < 1.4 {
                    self.stars[index] = self.spawn(true);
                }
                continue;
            }
            let depth = (1.0 - star.z / 4.0).clamp(0.0, 1.0);
            let lane = if ctx.config.theme == Palette::Rgb {
                (star.light * 4.99) as usize
            } else if star.light > 0.88 {
                0
            } else if star.light > 0.37 {
                3
            } else {
                1
            };
            let light = 0.12 + depth * 0.47 + star.light * 0.28 + ctx.audio.treble * 0.17;
            let trail = (0.19 + warp * 0.54 + ctx.audio.beat * 0.28) * (0.54 + depth);
            let (tx, ty) = project(star.z + trail);
            let (dx, dy) = (x - tx, y - ty);
            let steps = if depth > 0.37 {
                dx.abs().max(dy.abs()).round().min(16.0) as i32
            } else {
                0
            };
            let glyph = if dy.abs() < dx.abs() * 0.30 {
                if ctx.config.ascii { '-' } else { '─' }
            } else if dx.abs() < dy.abs() * 0.48 {
                if ctx.config.ascii { '|' } else { '│' }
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
                    if t > 0.72 { dot } else { glyph },
                    shade(lane, light * if t > 0.48 { 0.28 } else { 0.56 }),
                );
            }
            let point = if light > 0.76 && !ctx.config.ascii {
                '✦'
            } else if light > 0.57 {
                '+'
            } else {
                dot
            };
            f.put(
                x.round() as i32,
                y.round() as i32,
                point,
                shade(lane, light),
            );
        }
    }
}
