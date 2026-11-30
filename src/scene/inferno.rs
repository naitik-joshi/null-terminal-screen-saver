use super::{Rng, SceneFrame, hash};
use crate::{terminal::Frame, theme::shade};

const STEP: f32 = 1.0 / 28.0;

pub struct Inferno {
    heat: Vec<f32>,
    next: Vec<f32>,
    vents: Vec<f32>,
    grid: (usize, usize),
    rng: Rng,
    remainder: f32,
}

impl Inferno {
    pub fn new(seed: u32) -> Self {
        Self {
            heat: Vec::new(),
            next: Vec::new(),
            vents: Vec::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            remainder: 0.0,
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let canvas = (f.w * 91 / 100).max(1);
        let left = (f.w - canvas) / 2;
        let base = (f.h - (f.h / 17).max(1)).max(0);
        let width = ((canvas + 1) / 2).max(3) as usize;
        let height = (f.h * 3 / 4).clamp(4, 64) as usize;
        let intensity = f32::from(ctx.config.intensity) / 100.0;
        let pointer = ctx.mouse.map(|(x, y)| (x - left, base - y));
        if self.grid != (width, height) {
            self.grid = (width, height);
            self.heat.resize(width * height, 0.0);
            self.heat.fill(0.0);
            self.next.resize(width * height, 0.0);
            self.vents.resize(width, 0.0);
            for warm in (1..=(height + 5)).rev() {
                self.step(
                    ctx.time - warm as f32 * STEP,
                    intensity,
                    ctx.audio.bass,
                    pointer,
                );
            }
        }
        self.remainder += ctx.dt;
        while self.remainder >= STEP {
            self.step(
                ctx.time - self.remainder,
                intensity,
                ctx.audio.bass,
                pointer,
            );
            self.remainder -= STEP;
        }

        let ramp = if ctx.config.ascii {
            ['.', ':', '+', 'x', 'x', 'O', '#', '@', '@']
        } else {
            ['·', '.', ':', '╷', '+', '░', '▒', '▓', '█']
        };
        for rise in 0..height.min(base as usize + 1) {
            let row = base - rise as i32;
            for col in 0..width {
                let heat = self.heat[rise * width + col];
                let adjacent = self.heat[rise * width + (col + 1).min(width - 1)];
                for (offset, heat) in [heat, (heat + adjacent) * 0.5].into_iter().enumerate() {
                    let x = (col * 2 + offset) as i32;
                    if heat < 0.16 || x >= canvas {
                        continue;
                    }
                    let (lane, light) = match heat {
                        ..0.29 => (2, 0.28),
                        ..0.46 => (2, 0.52),
                        ..0.63 => (1, 0.62),
                        ..0.78 => (0, 0.74),
                        ..0.94 => (3, 0.90),
                        _ => (4, 1.0),
                    };
                    let index = ((heat - 0.16) * 9.1).clamp(0.0, 8.0) as usize;
                    f.put(left + x, row, ramp[index], shade(lane, light));
                }
            }
        }
        // Embers rise above the tongues on independent, staggered paths.
        let embers = (canvas / 10).min(25);
        for index in 0..embers {
            let time = ctx.time * (0.30 + ctx.audio.beat * 0.10) + index as f32 * 0.618;
            let phase = time.fract();
            let key = hash(index as u32 ^ (time.floor() as u32).wrapping_mul(19));
            let origin = ((key % 10_000) as f32 / 10_000.0 * 0.74 + 0.13) * canvas as f32;
            let wind = (phase * 3.2 + index as f32).sin() * (1.0 + phase * 5.5);
            let rise = height as f32 * (0.36 + 0.95 * phase);
            let glyph = if ctx.config.ascii { '.' } else { '·' };
            f.put(
                left + (origin + wind) as i32,
                base - rise as i32,
                glyph,
                shade(2, 0.51 * (1.0 - phase) + 0.07),
            );
        }
    }

    fn step(&mut self, time: f32, intensity: f32, bass: f32, mouse: Option<(i32, i32)>) {
        let (width, height) = self.grid;
        let plume = 0.83 + intensity * 0.16 + bass * 0.12;
        for col in 0..width {
            let x = col as f32 / (width - 1) as f32;
            let rim = (12.0 * x * (1.0 - x)).clamp(0.0, 1.0);
            let rolls = (x * 37.0 + (time * 1.55).sin() * 1.3).sin() * 0.54
                + (x * 61.0 - time * 2.1).sin() * 0.27
                + (x * 18.5 + time * 1.04).cos() * 0.19;
            let vent = (0.42 + rolls * 0.75).clamp(0.0, 1.0);
            let fuel = (0.31 + vent * 0.58 + self.rng.unit() * 0.09) * rim * plume;
            self.vents[col] = self.vents[col] * 0.74 + fuel * 0.26;
            self.next[col] = self.vents[col] * 1.39;
        }
        for rise in 1..height {
            let age = rise as f32 / height as f32;
            let curl = (time * 1.6 + rise as f32 * 0.21).sin();
            let drift = curl * 0.40 + (time * 0.53 + rise as f32 * 0.63).cos() * 0.25;
            let below = (rise - 1) * width;
            let lower = rise.saturating_sub(2) * width;
            for col in 0..width {
                let l = col.saturating_sub(1);
                let r = (col + 1).min(width - 1);
                let noise = self.rng.unit();
                let a = 0.17 + drift * 0.16;
                let b = 0.17 - drift * 0.16;
                let lifted = self.heat[below + l] * a
                    + self.heat[below + r] * b
                    + self.heat[below + col] * 0.44
                    + self.heat[lower + col] * 0.22;
                let point = mouse.map_or(0.0, |(x, y)| {
                    (1.0 - (x.abs_diff((col * 2) as i32) as f32
                        + y.abs_diff(rise as i32) as f32 * 2.0)
                        / 12.0)
                        .max(0.0)
                        * 0.12
                });
                let source = (col as f32 - curl * age * 3.1)
                    .round()
                    .clamp(0.0, (width - 1) as f32) as usize;
                let tongue = 0.17 + self.vents[source].powi(2) * 1.04 + bass * 0.17;
                let feather = (age - tongue).max(0.0) * 0.39;
                let cooling = (0.88 + noise * 0.87) * (0.53 - bass * 0.19) / height as f32;
                self.next[rise * width + col] =
                    (lifted + point - cooling - feather - noise * 0.008).max(0.0);
            }
        }
        std::mem::swap(&mut self.heat, &mut self.next);
    }
}
