use crate::{config::Palette, terminal::Frame, theme::shade};

use super::{Rng, SceneFrame};

pub struct Inferno {
    heat: Vec<f32>,
    next: Vec<f32>,
    fuel: Vec<f32>,
    rng: Rng,
    w: usize,
    h: usize,
    remainder: f32,
}

impl Inferno {
    pub fn new(seed: u32) -> Self {
        Self {
            heat: Vec::new(),
            next: Vec::new(),
            fuel: Vec::new(),
            rng: Rng::new(seed),
            w: 0,
            h: 0,
            remainder: 0.0,
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        // Keep the flame bed centered and its visible area bounded in fullscreen.
        let width = f.w.min(126);
        let origin = (f.w - width) / 2;
        let w = ((width + 1) / 2).max(3) as usize;
        let max_height = (2_700 / width).clamp(16, 34);
        let h = (f.h * 4 / 5).clamp(3, max_height) as usize;
        let baseline = (f.h - 2).max(0);
        let pointer = ctx.mouse.map(|(x, y)| (x - origin, y));
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        if (self.w, self.h) != (w, h) {
            (self.w, self.h) = (w, h);
            self.heat.resize(w * h, 0.0);
            self.heat.fill(0.0);
            self.next.resize(w * h, 0.0);
            self.fuel.resize(w, 0.0);
            self.fuel.fill(0.4);
            for warm in 0..h.min(22) {
                self.step(
                    ctx,
                    intensity,
                    baseline,
                    ctx.time - (22 - warm) as f32 * 0.033,
                    pointer,
                );
            }
        }

        self.remainder += ctx.dt;
        while self.remainder >= 1.0 / 30.0 {
            self.step(ctx, intensity, baseline, ctx.time - self.remainder, pointer);
            self.remainder -= 1.0 / 30.0;
        }

        let ramp = b" .,:;*oxO#%@";
        let scale = (ramp.len() - 1) as f32;
        for row in (0..h).rev() {
            let y = baseline - row as i32;
            if y < 0 {
                continue;
            }
            let tone = 0.86 - row as f32 / h as f32 * 0.52;
            for col in 0..w {
                let center = self.heat[row * w + col];
                let right = self.heat[row * w + (col + 1).min(w - 1)];
                for (offset, heat) in [center, (center + right) * 0.5].into_iter().enumerate() {
                    if (col * 2 + offset) as i32 >= width {
                        break;
                    }
                    let index = (heat.clamp(0.0, 1.0) * scale) as usize;
                    if index < 1 {
                        continue;
                    }
                    let lane = match ctx.config.theme {
                        Palette::Amber if heat < 0.40 => 2,
                        Palette::Amber if heat < 0.67 => 1,
                        Palette::Ice if heat < 0.52 => 1,
                        Palette::Rgb => (4.99 * (1.0 - heat.min(1.0))) as usize,
                        _ if heat > 0.91 => 4,
                        _ if heat < 0.54 => 1,
                        _ => 0,
                    };
                    f.put(
                        origin + (col * 2 + offset) as i32,
                        y,
                        ramp[index] as char,
                        shade(lane, tone),
                    );
                }
            }
        }
    }

    fn step(
        &mut self,
        ctx: &SceneFrame<'_>,
        intensity: f32,
        baseline: i32,
        time: f32,
        mouse: Option<(i32, i32)>,
    ) {
        let w = self.w;
        let h = self.h;
        let bass = ctx.audio.bass;
        let turbulence = ctx.audio.treble * 0.6 + ctx.audio.beat * 0.35;
        let cooling = (0.84 - intensity * 0.27 - bass * 0.23) / h.max(10) as f32;
        let drift = (time * 0.63).sin();
        for x in 0..w {
            let p = x as f32 / (w - 1) as f32;
            let edge = (p * (1.0 - p) * 8.6).min(1.0);
            let trend =
                0.74 + (p * 27.0 + time * 1.8).sin() * 0.10 + (p * 46.0 - time * 2.4).cos() * 0.08;
            let heat =
                ((trend + self.rng.unit() * 0.42) * edge + bass * 0.22 + ctx.audio.energy * 0.07)
                    .min(1.22);
            self.fuel[x] += (heat - self.fuel[x]) * 0.38;
            self.next[x] = self.fuel[x];
        }
        for row in 1..h {
            let y = baseline - row as i32;
            for x in 0..w {
                let random = self.rng.unit();
                let wobble = random + drift * 0.18;
                let shifted = if wobble > 0.69 - turbulence * 0.12 {
                    (x + 1).min(w - 1)
                } else if wobble < 0.30 + turbulence * 0.11 {
                    x.saturating_sub(1)
                } else {
                    x
                };
                let below = (row - 1) * w;
                let diffused = self.heat[below + shifted] * 0.75
                    + (self.heat[below + shifted.saturating_sub(1)]
                        + self.heat[below + (shifted + 1).min(w - 1)])
                        * 0.125;
                let pointer = mouse.map_or(0.0, |(px, py)| {
                    let distance = (x as i32 * 2 - px).abs() + (y - py).abs() * 3;
                    (1.0 - distance as f32 / 11.0).max(0.0) * 0.15
                });
                let lower = if row > 2 {
                    self.heat[(row - 3) * w + shifted] * 0.24
                } else {
                    diffused * 0.24
                };
                let heat = diffused * 0.60 + self.heat[row * w + x] * 0.16 + lower;
                self.next[row * w + x] =
                    (heat + pointer - cooling * (0.65 + random * 1.05) - 0.015 * random).max(0.0);
            }
        }
        std::mem::swap(&mut self.heat, &mut self.next);
    }
}
