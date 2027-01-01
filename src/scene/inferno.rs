use super::{Rng, SceneFrame, hash};
use crate::{
    canvas::{ease, quarters},
    terminal::{Cell, Frame},
    theme::{INK, Ink, flow},
};

const STEP: f32 = 1.0 / 36.0;
/// Flames are drawn in flat bands, like ink, from ember red to white heat.
const BANDS: usize = 5;
/// Heat at which each band begins. The dark rim is thin and the core is small.
const HEAT: [f32; BANDS] = [0.10, 0.17, 0.31, 0.55, 0.80];

/// Heat thrown in by a click. It climbs and spreads as it cools.
struct Burst {
    x: f32,
    y: f32,
    age: f32,
}

pub struct Inferno {
    heat: Vec<f32>,
    next: Vec<f32>,
    vents: Vec<f32>,
    tongues: Vec<f32>,
    grid: (usize, usize),
    rng: Rng,
    remainder: f32,
    draft: f32,
    bursts: Vec<Burst>,
}

impl Inferno {
    pub fn new(seed: u32) -> Self {
        Self {
            heat: Vec::new(),
            next: Vec::new(),
            vents: Vec::new(),
            tongues: Vec::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            remainder: 0.0,
            draft: 0.0,
            bursts: Vec::new(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        // The simulation uses one column for every two on screen, and rows half
        // a cell tall. It reaches past both edges so the fire has no sides.
        let width = ((f.w + 9) / 2).max(6) as usize;
        let height = (f.h * 2).clamp(8, 160) as usize;
        let intensity = f32::from(ctx.config.intensity) / 100.0;
        let push = ctx.audio.bass + ctx.audio.beat * 0.36;
        let place = |(x, y): (i32, i32)| ((x + 4) as f32 * 0.5, ((f.h - y) * 2) as f32);
        let pointer = ctx.mouse.map(place);
        if let Some((x, y)) = ctx.click.map(place) {
            self.bursts.push(Burst { x, y, age: 0.0 });
        }
        for burst in &mut self.bursts {
            burst.age += ctx.dt;
            burst.y += ctx.dt * 26.0;
        }
        self.bursts.retain(|burst| burst.age < 0.55);
        // The pointer leans the whole fire a little, as if something drew breath.
        let lean = pointer.map_or(0.0, |(x, _)| (x / width as f32 - 0.5) * 1.6);
        self.draft = ease(self.draft, lean, 1.8, ctx.dt);
        if self.grid != (width, height) {
            self.grid = (width, height);
            self.heat.clear();
            self.heat.resize(width * height, 0.0);
            self.next.clear();
            self.next.resize(width * height, 0.0);
            self.vents.resize(width, 0.0);
            self.tongues.resize(width, 0.0);
            for warm in (1..=(height + 8)).rev() {
                self.step(ctx.time - warm as f32 * STEP, intensity, push, pointer);
            }
        }
        self.remainder += ctx.dt;
        while self.remainder >= STEP {
            self.step(ctx.time - self.remainder, intensity, push, pointer);
            self.remainder -= STEP;
        }

        let mix = self.remainder / STEP;
        let mut inks: [Ink; BANDS + 1] = [INK; BANDS + 1];
        for (band, ink) in inks.iter_mut().enumerate().skip(1) {
            *ink = flow([0.20, 0.36, 0.56, 0.74, 0.92][band - 1]);
        }
        let wide = (f.w * 2) as usize;
        let mut upper: Vec<Ink> = vec![INK; wide];
        let mut lower = upper.clone();
        let sample = |rise: usize, out: &mut [Ink]| {
            let row = rise.min(height - 1) * width;
            for (x, ink) in out.iter_mut().enumerate() {
                let at = (x as f32 * 0.5 + 4.25) * 0.5;
                let (col, t) = (at as usize, at.fract());
                let value = |i: usize| self.next[i] + (self.heat[i] - self.next[i]) * mix;
                let here = value(row + col);
                let heat = here + (value(row + (col + 1).min(width - 1)) - here) * t;
                let band = HEAT.iter().take_while(|&&limit| heat >= limit).count();
                *ink = inks[band];
            }
        };
        for y in 0..f.h {
            let rise = (f.h - 1 - y) as usize * 2;
            sample(rise + 1, &mut upper);
            sample(rise, &mut lower);
            for x in 0..f.w {
                let i = x as usize * 2;
                let four = [upper[i], upper[i + 1], lower[i], lower[i + 1]];
                if four == [INK; 4] {
                    continue;
                }
                // Fine edges go where they show: against the dark.
                f.set(
                    x,
                    y,
                    if four.contains(&INK) {
                        quarters(four)
                    } else {
                        Cell::solid(four[usize::from(four[3] == four[1]) * 3])
                    },
                );
            }
        }
        self.embers(f, ctx);
    }

    /// Sparks leave the tips on their own wandering paths.
    fn embers(&self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let count = (f.w as f32 / 7.0 * (1.0 + ctx.audio.beat * 0.9)).min(64.0) as i32;
        for index in 0..count {
            let time = ctx.time * (0.17 + (index % 5) as f32 * 0.021) + index as f32 * 0.618;
            let life = time.fract();
            let key = hash(index as u32 ^ (time.floor() as u32).wrapping_mul(19));
            let origin = (key % 10_000) as f32 / 10_000.0;
            let drift = (life * 5.2 + index as f32).sin() * (1.5 + life * 5.0);
            let x = origin * f.w as f32 + drift + self.draft * life * 16.0;
            let y = f.h as f32 * (0.78 - 0.80 * life);
            let light = (1.0 - life).powf(0.7) * if key.is_multiple_of(4) { 0.9 } else { 0.62 };
            if light > 0.12 {
                f.speck((x * 2.0) as i32, (y * 2.0) as i32, flow(light));
            }
        }
    }

    fn step(&mut self, time: f32, intensity: f32, bass: f32, mouse: Option<(f32, f32)>) {
        let (width, height) = self.grid;
        let plume = 0.79 + intensity * 0.20 + bass * 0.20;
        let flutter = (time * 1.55).sin() * 1.3;
        let wind = (time * 0.69).sin() + self.draft * 1.5;
        let cooling = (0.47 - bass * 0.17) / height as f32;
        for col in 0..width {
            let x = col as f32 / (width - 1) as f32;
            let rolls = (x * 37.0 + flutter).sin() * 0.50
                + (x * 61.0 - time * 2.1).sin() * 0.28
                + (x * 15.5 + time * 0.84).cos() * 0.30;
            let vent = (0.44 + rolls * 0.72).clamp(0.0, 1.0);
            let fuel = (0.32 + vent * 0.57 + self.rng.unit() * 0.10) * plume;
            self.vents[col] = self.vents[col] * 0.74 + fuel * 0.26;
            self.next[col] = self.vents[col] * 1.37;
            self.tongues[col] = 0.10 + self.vents[col].powi(2) * 0.92 + bass * 0.17;
        }
        for rise in 1..height {
            let age = rise as f32 / height as f32;
            let curl = (time * 1.6 + rise as f32 * 0.17).sin();
            let drift = curl * (0.54 + bass * 0.33)
                + (time * 0.43 + rise as f32 * 0.11).cos() * 0.31
                + self.draft * 0.8;
            let below = (rise - 1) * width;
            let lower = rise.saturating_sub(3) * width;
            let shift = (-(curl + wind) * age * 6.8).round() as i32;
            let (a, b) = (0.17 + drift * 0.13, 0.17 - drift * 0.13);
            for col in 0..width {
                let l = col.saturating_sub(1);
                let r = (col + 1).min(width - 1);
                let noise = self.rng.unit();
                let lifted = self.heat[below + l] * a
                    + self.heat[below + r] * b
                    + self.heat[below + col] * 0.44
                    + self.heat[lower + col] * 0.22;
                let source = (col as i32 + shift).clamp(0, (width - 1) as i32) as usize;
                let feather = (age - self.tongues[source]).max(0.0) * 0.17;
                let cooling = (0.86 + noise * 0.90) * cooling;
                self.next[rise * width + col] =
                    (lifted - cooling - feather - noise * 0.005).max(0.0);
            }
        }
        // A hand in the fire parts it: cool in the middle, hot around the rim.
        if let Some((x, y)) = mouse {
            self.stir(x, y, 5.5, |distance| {
                if distance < 0.62 {
                    -0.16 * (0.62 - distance)
                } else {
                    0.10 * (1.0 - distance)
                }
            });
        }
        for i in 0..self.bursts.len() {
            let Burst { x, y, age } = self.bursts[i];
            let fade = 1.0 - age / 0.55;
            self.stir(x, y, 4.0 + age * 14.0, |distance| {
                0.34 * fade * (1.0 - distance)
            });
        }
        std::mem::swap(&mut self.heat, &mut self.next);
    }

    fn stir(&mut self, x: f32, y: f32, radius: f32, amount: impl Fn(f32) -> f32) {
        let (width, height) = self.grid;
        for rise in ((y - radius * 2.0).max(1.0) as usize)
            ..((y + radius * 2.0).max(0.0) as usize).min(height)
        {
            for col in
                ((x - radius).max(0.0) as usize)..((x + radius + 1.0).max(0.0) as usize).min(width)
            {
                let distance =
                    ((col as f32 - x) / radius).hypot((rise as f32 - y) / (radius * 2.0));
                if distance < 1.0 {
                    let heat = &mut self.next[rise * width + col];
                    *heat = (*heat + amount(distance)).clamp(0.0, 1.15);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    #[test]
    fn a_click_throws_heat_that_rises() {
        let config = Config::default();
        let play = |clicked: bool| {
            let mut scene = Inferno::new(7);
            let mut frame = Frame::new(100, 32);
            for tick in 0..24 {
                frame.clear();
                scene.draw(
                    &mut frame,
                    &SceneFrame {
                        dt: 1.0 / 60.0,
                        time: 4.0 + tick as f32 / 60.0,
                        config: &config,
                        audio: Signal::default(),
                        mouse: None,
                        click: (clicked && tick == 1).then_some((50, 7)),
                    },
                );
            }
            let width = scene.grid.0;
            scene.heat[50 * width..58 * width].iter().sum::<f32>()
        };
        assert!(play(true) > play(false) + 4.0);
    }
}
