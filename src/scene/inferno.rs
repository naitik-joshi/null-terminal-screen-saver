use super::{Rng, SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{INK, shade},
};

const STEP: f32 = 1.0 / 36.0;
const HEAT: [f32; 9] = [0.13, 0.21, 0.31, 0.44, 0.58, 0.71, 0.82, 0.91, 0.99];

pub struct Inferno {
    heat: Vec<f32>,
    next: Vec<f32>,
    vents: Vec<f32>,
    tongues: Vec<f32>,
    visible: Vec<[u8; 2]>,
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
            tongues: Vec::new(),
            visible: Vec::new(),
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
        let height = (f.h * 3 / 2).clamp(8, 120) as usize;
        let intensity = f32::from(ctx.config.intensity) / 100.0;
        let pointer = ctx.mouse.map(|(x, y)| (x - left, (base - y) * 2));
        if self.grid != (width, height) {
            self.grid = (width, height);
            self.heat.resize(width * height, 0.0);
            self.heat.fill(0.0);
            self.next.resize(width * height, 0.0);
            self.vents.resize(width, 0.0);
            self.tongues.resize(width, 0.0);
            self.visible.resize(canvas as usize * (height / 2), [0; 2]);
            self.visible.fill([0; 2]);
            for warm in (1..=(height + 5)).rev() {
                self.step(
                    ctx.time - warm as f32 * STEP,
                    intensity,
                    ctx.audio.bass + ctx.audio.beat * 0.36,
                    pointer,
                );
            }
        }
        self.remainder += ctx.dt;
        while self.remainder >= STEP {
            self.step(
                ctx.time - self.remainder,
                intensity,
                ctx.audio.bass + ctx.audio.beat * 0.36,
                pointer,
            );
            self.remainder -= STEP;
        }

        self.visible.resize(canvas as usize * (height / 2), [0; 2]);
        let mix = (self.remainder / STEP).clamp(0.0, 1.0);
        let temperature = |rise: usize, column: usize| {
            let i = rise * width + column;
            self.next[i] + (self.heat[i] - self.next[i]) * mix
        };
        let inks = [
            INK,
            shade(2, 0.29),
            shade(2, 0.47),
            shade(2, 0.65),
            shade(1, 0.64),
            shade(0, 0.76),
            shade(0, 0.92),
            shade(3, 0.91),
            shade(3, 1.0),
            shade(4, 0.93),
        ];
        let low_ramp = if ctx.config.ascii {
            ['.', ':', '+', 'x', 'O', '#', '@']
        } else {
            ['·', '·', ':', '░', '▒', '▓', '█']
        };
        for rise in 0..(height / 2).min(base as usize + 1) {
            let row = base - rise as i32;
            let mut lower = temperature(rise * 2, 0);
            let mut upper = temperature(rise * 2 + 1, 0);
            for col in 0..width {
                let right = (col + 1).min(width - 1);
                let next_upper = temperature(rise * 2 + 1, right);
                let next_lower = temperature(rise * 2, right);
                let pairs = [
                    (upper, lower),
                    ((upper + next_upper) * 0.5, (lower + next_lower) * 0.5),
                ];
                upper = next_upper;
                lower = next_lower;
                for (offset, (upper, lower)) in pairs.into_iter().enumerate() {
                    let x = (col * 2 + offset) as i32;
                    if x >= canvas {
                        continue;
                    }
                    let tile = &mut self.visible[rise * canvas as usize + x as usize];
                    let near = pointer.is_some_and(|(mx, my)| {
                        x.abs_diff(mx) + (rise as i32 * 2).abs_diff(my) < 15
                    });
                    let settle = if near { 0.012 } else { 0.031 };
                    tile[0] = heat_band(upper, tile[0], settle);
                    tile[1] = heat_band(lower, tile[1], settle);
                    let hot = tile[0].max(tile[1]);
                    if hot == 0 {
                        continue;
                    }
                    if ctx.config.ascii || hot <= 3 {
                        let glyph = low_ramp[usize::from(hot.saturating_sub(1)).min(6)];
                        f.put(left + x, row, glyph, inks[hot as usize]);
                    } else {
                        f.halves(
                            left + x,
                            row,
                            inks[tile[0] as usize],
                            inks[tile[1] as usize],
                        );
                    }
                }
            }
        }
        // Embers rise above the tongues on independent, staggered paths.
        let embers = ((canvas as f32 / 9.0) * (1.0 + ctx.audio.beat * 0.82)).min(44.0) as i32;
        for index in 0..embers {
            let time = ctx.time * 0.32 + index as f32 * 0.618;
            let phase = time.fract();
            let key = hash(index as u32 ^ (time.floor() as u32).wrapping_mul(19));
            let origin = ((key % 10_000) as f32 / 10_000.0 * 0.74 + 0.13) * canvas as f32;
            let wind = (phase * 3.2 + index as f32).sin() * (1.0 + phase * 5.5);
            let rise = height as f32 * (0.16 + 0.64 * phase);
            let glyph = if ctx.config.ascii {
                '.'
            } else if key.is_multiple_of(9) && phase < 0.53 {
                '✦'
            } else {
                '·'
            };
            f.put(
                left + (origin + wind) as i32,
                base - rise as i32,
                glyph,
                shade(
                    if phase < 0.27 { 3 } else { 2 },
                    0.62 * (1.0 - phase) + 0.11,
                ),
            );
        }
    }

    fn step(&mut self, time: f32, intensity: f32, bass: f32, mouse: Option<(i32, i32)>) {
        let (width, height) = self.grid;
        let plume = 0.79 + intensity * 0.20 + bass * 0.20;
        let flutter = (time * 1.55).sin() * 1.3;
        let wind = (time * 0.69).sin();
        let cooling = (0.53 - bass * 0.19) / height as f32;
        for col in 0..width {
            let x = col as f32 / (width - 1) as f32;
            let rim = (12.0 * x * (1.0 - x)).clamp(0.0, 1.0);
            let rolls = (x * 37.0 + flutter).sin() * 0.54
                + (x * 61.0 - time * 2.1).sin() * 0.27
                + (x * 18.5 + time * 1.04).cos() * 0.19;
            let vent = (0.42 + rolls * 0.75).clamp(0.0, 1.0);
            let fuel = (0.31 + vent * 0.58 + self.rng.unit() * 0.09) * rim * plume;
            self.vents[col] = self.vents[col] * 0.74 + fuel * 0.26;
            self.next[col] = self.vents[col] * 1.39;
            self.tongues[col] = 0.17 + self.vents[col].powi(2) * 1.04 + bass * 0.17;
        }
        for rise in 1..height {
            let age = rise as f32 / height as f32;
            let curl = (time * 1.6 + rise as f32 * 0.21).sin();
            let drift =
                curl * (0.54 + bass * 0.33) + (time * 0.43 + rise as f32 * 0.13).cos() * 0.31;
            let below = (rise - 1) * width;
            let lower = rise.saturating_sub(3) * width;
            let shift = (-(curl + wind) * age * 6.4).round() as i32;
            let a = 0.17 + drift * 0.16;
            let b = 0.17 - drift * 0.16;
            let near = mouse.and_then(|(x, y)| {
                let reach = 12.0 - y.abs_diff(rise as i32) as f32 * 2.0;
                (reach > 0.0).then_some((x, reach))
            });
            for col in 0..width {
                let l = col.saturating_sub(1);
                let r = (col + 1).min(width - 1);
                let noise = self.rng.unit();

                let lifted = self.heat[below + l] * a
                    + self.heat[below + r] * b
                    + self.heat[below + col] * 0.44
                    + self.heat[lower + col] * 0.22;
                let point = near.map_or(0.0, |(x, reach)| {
                    (reach - x.abs_diff((col * 2) as i32) as f32).max(0.0) * 0.01
                });
                let source = (col as i32 + shift).clamp(0, (width - 1) as i32) as usize;
                let feather = (age - self.tongues[source]).max(0.0) * 0.20;
                let cooling = (0.88 + noise * 0.87) * cooling;
                self.next[rise * width + col] =
                    (lifted + point - cooling - feather - noise * 0.005).max(0.0);
            }
        }
        std::mem::swap(&mut self.heat, &mut self.next);
    }
}

fn heat_band(value: f32, previous: u8, settle: f32) -> u8 {
    let previous = previous as usize;
    let guard = |index| if index < 2 { settle * 0.43 } else { settle };
    let mut band = previous;
    while band < HEAT.len() && value >= HEAT[band] + guard(band) {
        band += 1;
    }
    while band > 0 && value < HEAT[band - 1] - guard(band - 1) {
        band -= 1;
    }
    band as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_heat_changes_keep_the_previous_visible_color() {
        assert_eq!(heat_band(0.45, 3, 0.031), 3);
        assert_eq!(heat_band(0.43, 4, 0.031), 4);
        assert_eq!(heat_band(0.49, 3, 0.031), 4);
        assert_eq!(heat_band(0.40, 4, 0.031), 3);
        assert_eq!(heat_band(0.0, 9, 0.031), 0);
    }
}
