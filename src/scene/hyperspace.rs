use crate::{config::Palette, terminal::Frame, theme::shade};

use super::{Rng, SceneFrame};

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
    z: f32,
    shine: f32,
}

pub struct Hyperspace {
    stars: Vec<Star>,
    rng: Rng,
    center: (f32, f32),
}

impl Hyperspace {
    pub fn new(seed: u32) -> Self {
        Self {
            stars: Vec::new(),
            rng: Rng::new(seed),
            center: (0.0, 0.0),
        }
    }

    fn scatter(&mut self, incoming: bool) -> Star {
        Star {
            x: (self.rng.unit() - 0.5) * 4.6,
            y: (self.rng.unit() - 0.5) * 2.7,
            z: if incoming {
                1.9 + self.rng.unit() * 0.9
            } else {
                0.25 + self.rng.unit() * 2.55
            },
            shine: self.rng.unit(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let count =
            ((f.w * f.h) as f32 * (0.052 + 0.061 * intensity + ctx.audio.beat * 0.048)) as usize;
        let count = count.clamp(12, 370);
        while self.stars.len() < count {
            let new = self.scatter(false);
            self.stars.push(new);
        }

        let phase = ctx.time % 15.0;
        let warp = ((phase - 12.0).max(0.0) * (15.0 - phase) * 0.36).min(1.0);
        let velocity = (0.38 + intensity * 0.43 + warp * 0.45)
            * (1.0 + ctx.audio.bass * 0.83 + ctx.audio.beat * 0.95);
        let norm = ctx.mouse.map_or((0.49, 0.43), |(x, y)| {
            (
                0.36 + 0.28 * x as f32 / f.w as f32,
                0.31 + 0.30 * y as f32 / f.h as f32,
            )
        });
        if self.center.0 == 0.0 {
            self.center = norm;
        }
        let ease = (ctx.dt * 4.2).min(1.0);
        self.center.0 += (norm.0 - self.center.0) * ease;
        self.center.1 += (norm.1 - self.center.1) * ease;
        let cx = f.w as f32 * self.center.0;
        let cy = f.h as f32 * self.center.1;
        let view = (f.w as f32 * 0.29).min(f.h as f32 * 1.0);
        let trail = 0.09 + intensity * 0.10 + ctx.audio.bass * 0.24 + warp * 0.22;

        for i in 0..count {
            let mut star = self.stars[i];
            star.z -= (0.8 + star.shine * 0.38) * velocity * ctx.dt;
            if star.z <= 0.15 {
                self.stars[i] = self.scatter(true);
                continue;
            }
            self.stars[i] = star;
            let project = |z| (cx + star.x * view / z, cy + star.y * view * 0.52 / z);
            let (x, y) = project(star.z);
            if x < 0.0 || x >= f.w as f32 || y < 0.0 || y >= f.h as f32 {
                if star.z < 0.43 {
                    self.stars[i] = self.scatter(true);
                }
                continue;
            }
            let (tail_x, tail_y) = project(star.z + trail);
            let dx = x - tail_x;
            let dy = y - tail_y;
            let steps = (dx.abs().max(dy.abs()).round() as i32).min(9);
            let depth = (1.0 - star.z / 2.8).max(0.0);
            let bright = depth * 0.50 + star.shine * 0.25 + ctx.audio.treble * 0.19 + 0.12;
            let lane = if ctx.config.theme == Palette::Rgb {
                (star.shine * 4.99) as usize
            } else if star.shine > 0.82 {
                0
            } else if star.shine > 0.42 {
                3
            } else {
                1
            };
            for step in 1..=steps {
                let t = step as f32 / (steps + 1) as f32;
                let glyph = if step > 2 {
                    '.'
                } else if dy.abs() < dx.abs() * 0.25 {
                    '-'
                } else if dx.abs() < dy.abs() * 0.50 {
                    '|'
                } else if dx.signum() == dy.signum() {
                    '\\'
                } else {
                    '/'
                };
                f.put(
                    (x - dx * t).round() as i32,
                    (y - dy * t).round() as i32,
                    glyph,
                    shade(lane, bright * (0.42 - t * 0.25)),
                );
            }
            let glyph = if bright > 0.82 {
                '*'
            } else if bright > 0.62 {
                '+'
            } else if bright > 0.41 {
                ':'
            } else {
                '.'
            };
            f.put(
                x.round() as i32,
                y.round() as i32,
                glyph,
                shade(lane, bright),
            );
        }
    }
}
