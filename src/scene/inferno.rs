use super::{Rng, SceneFrame, hash};
use crate::{
    canvas::{Sparks, ease, lerp, noise, quarters},
    terminal::Frame,
    theme::{INK, Ink, flow},
};

const STEP: f32 = 1.0 / 40.0;
/// Flames are drawn in flat bands, like ink, from ember red to white heat. Each
/// is the heat where it begins and its place on the scene's gradient.
const BANDS: [(f32, f32); 8] = [
    (0.075, 0.14),
    (0.13, 0.25),
    (0.20, 0.38),
    (0.29, 0.51),
    (0.40, 0.64),
    (0.53, 0.76),
    (0.68, 0.88),
    (0.84, 1.00),
];

/// Cold air that rises through the flames and eats holes in them. Baked once as
/// a tile that repeats in both directions.
struct Air {
    tile: Vec<f32>,
}

impl Air {
    const SIDE: usize = 128;

    fn new() -> Self {
        /// Smooth noise that comes round again after a whole number of knots.
        fn round(x: f32, y: f32, (wide, tall): (i32, i32), seed: u32) -> f32 {
            let knot = |x: i32, y: i32| {
                let (x, y) = (x.rem_euclid(wide) as u32, y.rem_euclid(tall) as u32);
                (hash(x ^ y << 9 ^ seed << 20) >> 8 & 0xffff) as f32 / 65_535.0
            };
            let (ix, iy) = (x.floor() as i32, y.floor() as i32);
            let fade = |t: f32| t * t * (3.0 - 2.0 * t);
            let (tx, ty) = (fade(x - x.floor()), fade(y - y.floor()));
            lerp(
                lerp(knot(ix, iy), knot(ix + 1, iy), tx),
                lerp(knot(ix, iy + 1), knot(ix + 1, iy + 1), tx),
                ty,
            )
        }
        let side = Self::SIDE as f32;
        let tile = (0..Self::SIDE * Self::SIDE).map(|i| {
            let (x, y) = (
                (i % Self::SIDE) as f32 / side,
                (i / Self::SIDE) as f32 / side,
            );
            let coarse = round(x * 31.0, y * 9.0, (31, 9), 1);
            let fine = round(x * 60.0, y * 19.0, (60, 19), 2);
            ((coarse * 0.60 + fine * 0.40) * 1.75 - 0.35).clamp(0.0, 1.0)
        });
        Self {
            tile: tile.collect(),
        }
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        let side = Self::SIDE as i32;
        self.tile[(y.rem_euclid(side) * side + x.rem_euclid(side)) as usize]
    }
}

/// Heat on a grid of half rows, with the lowest row first.
#[derive(Default)]
struct Field {
    heat: Vec<f32>,
    next: Vec<f32>,
    alive: bool,
}

impl Field {
    fn resize(&mut self, cells: usize) {
        self.heat.clear();
        self.heat.resize(cells, 0.0);
        self.next.clear();
        self.next.resize(cells, 0.0);
        self.alive = false;
    }

    /// Everything hot moves up a little, leans with the wind and cools.
    fn rise(
        &mut self,
        (width, height): (usize, usize),
        wind: impl Fn(usize, usize) -> f32,
        cooling: impl Fn(usize, usize) -> f32,
    ) {
        let edge = width as i32 - 1;
        for rise in 1..height {
            let below = (rise - 1) * width;
            let deeper = rise.saturating_sub(2) * width;
            for col in 0..width {
                let lean = wind(col, rise);
                let whole = lean.floor();
                let from = (col as i32 - whole as i32).clamp(0, edge) as usize;
                let beside = from.saturating_sub(1);
                let other = (from + 1).min(width - 1);
                let moved = lerp(
                    self.heat[below + from],
                    self.heat[below + beside],
                    lean - whole,
                );
                let spread = (self.heat[below + beside] + self.heat[below + other]) * 0.5;
                let lifted = moved * 0.68 + spread * 0.10 + self.heat[deeper + from] * 0.22;
                self.next[rise * width + col] = (lifted - cooling(col, rise)).max(0.0);
            }
        }
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.heat, &mut self.next);
    }

    /// Add heat in a soft spot. Distances are in columns of the grid.
    fn warm(&mut self, (width, height): (usize, usize), (x, y): (f32, f32), size: f32, heat: f32) {
        let rows = ((y - size * 2.0).max(0.0) as usize)
            ..((y + size * 2.0 + 1.0).max(0.0) as usize).min(height);
        for rise in rows {
            let cols =
                ((x - size).max(0.0) as usize)..((x + size + 1.0).max(0.0) as usize).min(width);
            for col in cols {
                let away = ((col as f32 - x) / size).hypot((rise as f32 - y) / (size * 2.0));
                if away < 1.0 {
                    let here = &mut self.next[rise * width + col];
                    *here = here.max(heat * (1.0 - away * away)).min(1.1);
                    self.alive = true;
                }
            }
        }
    }
}

/// A place the pointer has just set alight.
struct Ember {
    at: (f32, f32),
    size: f32,
    age: f32,
    life: f32,
}

pub struct Inferno {
    /// Heat of the main fire, a column wide and half a row tall.
    fire: Vec<f32>,
    /// A second fire that burns only where somebody lit it.
    wisps: Field,
    air: Air,
    grid: (usize, usize),
    rng: Rng,
    remainder: f32,
    draft: f32,
    embers: Vec<Ember>,
    last: Option<(f32, f32)>,
    sparks: Sparks,
    due: f32,
}

impl Inferno {
    pub fn new(seed: u32) -> Self {
        Self {
            fire: Vec::new(),
            wisps: Field::default(),
            air: Air::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            remainder: 0.0,
            draft: 0.0,
            embers: Vec::new(),
            last: None,
            sparks: Sparks::default(),
            due: 0.0,
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        // The simulation uses one column for every two on screen, and rows half
        // a cell tall. It reaches past both edges so the fire has no sides.
        let width = ((f.w + 9) / 2).max(6) as usize;
        let height = (f.h * 2).clamp(8, 160) as usize;
        let push = ctx.audio.bass + ctx.audio.beat * 0.36;
        if self.grid != (width, height) {
            self.grid = (width, height);
            self.wisps.resize(width * height);
            self.embers.clear();
            self.sparks.clear();
            self.last = None;
        }
        self.handle(f, ctx);
        self.remainder += ctx.dt;
        while self.remainder >= STEP {
            self.step(ctx.time - self.remainder, push);
            self.remainder -= STEP;
        }
        self.kindle(f, ctx);
        self.paint(f);
        self.fly(f, ctx);
    }

    /// Anything the pointer passes over catches fire and burns for a moment.
    fn handle(&mut self, f: &Frame, ctx: &SceneFrame<'_>) {
        let place = |(x, y): (i32, i32)| ((x + 4) as f32 * 0.5, ((f.h - y) * 2) as f32 - 1.0);
        let pointer = ctx.mouse.map(place);
        for ember in &mut self.embers {
            ember.age += ctx.dt;
        }
        self.embers.retain(|ember| ember.age < ember.life);
        let size = (self.grid.1 as f32 / 40.0).clamp(1.0, 2.6);
        if let Some(to) = pointer {
            let from = self.last.unwrap_or(to);
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let far = dx.hypot(dy * 0.5);
            // Light the whole path, however far apart two reports were.
            let steps = (far / (size * 0.6)).ceil().min(60.0);
            for step in 1..=steps as i32 {
                let t = step as f32 / steps;
                self.embers.push(Ember {
                    at: (from.0 + dx * t, from.1 + dy * t),
                    size: size * (0.9 + (far * 0.05).min(0.7)),
                    age: 0.0,
                    life: 0.34 + (far * 0.05).min(0.5),
                });
            }
            let spare = self.embers.len().saturating_sub(400);
            self.embers.drain(..spare);
            if far > 0.5 && ctx.dt > 0.0 {
                let count = (far * 0.7).min(9.0) as i32;
                for _ in 0..count.max(i32::from(self.rng.unit() < 0.5)) {
                    let (a, b, c) = (self.rng.unit(), self.rng.unit(), self.rng.unit());
                    let t = self.rng.unit();
                    let (x, y) = (from.0 + dx * t, from.1 + dy * t);
                    let at = (x * 2.0 - 4.0, f.h as f32 * 2.0 - y - 1.0);
                    let pace = (far * 5.0).min(26.0);
                    let way = (dx / far * pace + (a - 0.5) * 22.0, -(6.0 + b * 20.0));
                    self.sparks.throw(at, way, 0.5 + c * 0.9);
                }
            }
            // Held still, it goes on burning like a torch.
            self.embers.push(Ember {
                at: to,
                size: size * 0.9,
                age: 0.0,
                life: 0.06,
            });
        }
        self.last = pointer;
        if let Some((x, y)) = ctx.click {
            let (gx, gy) = place((x, y));
            for i in 0..26 {
                let turn = i as f32 / 26.0 * std::f32::consts::TAU;
                let out = size * (1.6 + self.rng.unit() * 2.6);
                self.embers.push(Ember {
                    at: (gx + turn.cos() * out, gy + turn.sin() * out * 2.0),
                    size: size * (1.1 + self.rng.unit() * 0.9),
                    age: 0.0,
                    life: 0.25 + self.rng.unit() * 0.5,
                });
            }
            self.sparks.burst((x as f32, y as f32 * 2.0), 70, 64.0, 1.5);
        }
        // The pointer leans the whole fire a little, as if something drew breath.
        let lean = pointer.map_or(0.0, |(x, _)| (x / self.grid.0 as f32 - 0.5) * 1.5);
        self.draft = ease(self.draft, lean, 1.8, ctx.dt);
    }

    /// Three rows of flames, the tallest and darkest at the back. Each tongue
    /// narrows to a point, and waves run up it from the coals.
    fn kindle(&mut self, f: &Frame, ctx: &SceneFrame<'_>) {
        let (w, h) = (f.w as usize + 1, f.h as usize * 2);
        let tall = h as f32;
        let time = ctx.time;
        let bass = ctx.audio.bass + ctx.audio.beat * 0.36;
        let strength = 0.62 + f32::from(ctx.config.intensity) / 100.0 * 0.42 + bass * 0.34;
        self.fire.clear();
        self.fire.resize(w * h, 0.0);
        let scroll = time * 52.0;
        for (layer, &(height, width, gap, heat)) in [
            (0.74, 0.150, 0.100, 0.40),
            (0.58, 0.125, 0.086, 0.74),
            (0.40, 0.098, 0.070, 1.06),
        ]
        .iter()
        .enumerate()
        {
            let gap = (gap * tall).max(3.0);
            let shift = layer as f32 * 31.7;
            let count = (w as f32 / gap).ceil() as i32 + 3;
            for index in -2..count {
                let seed = index as f32 * 1.37 + shift;
                let part = |n: u32| {
                    (hash((index + 64) as u32 * 977 + n + layer as u32 * 131) & 255) as f32 / 255.0
                };
                // Wide slow swells decide where the fire is high today, and each
                // tongue leaps on its own.
                let swell = noise(index as f32 * gap / tall * 1.5 + shift, time * 0.22);
                let leap = noise(seed * 3.1, time * (1.5 + part(1) * 0.8));
                let high = height * tall * strength * (0.30 + swell * 0.66 + leap * 0.52);
                let half = width * tall * (0.72 + part(2) * 0.56);
                let foot = (index as f32 + 0.5 + (part(3) - 0.5) * 0.7) * gap
                    + (time * 0.5 + seed).sin() * gap * 0.25;
                let (pace, turn) = (4.2 + part(4) * 1.6, part(5) * 6.3);
                let lean = self.draft * 0.34 + (time * 0.61).sin() * 0.05;
                for up in 0..((high * 1.22) as usize).min(h) {
                    let v = up as f32 / high;
                    let wave = (up as f32 * 7.4 / tall - time * pace + turn).sin();
                    let middle = foot + wave * half * 0.62 * v.min(1.0) + lean * up as f32;
                    // Full near the foot, then drawn out to a point.
                    let taper = (1.0 - v).max(0.0).powf(0.80) * (0.66 + v * 0.80) + 0.05;
                    let reach = half * taper.min(0.95);
                    let (from, to) = ((middle - reach).floor(), (middle + reach).ceil());
                    let row = up * w;
                    for x in (from.max(0.0) as usize)..(to.max(0.0) as usize + 1).min(w) {
                        let aside = (x as f32 - middle) / reach;
                        let body = 1.0 - aside * aside;
                        if body <= 0.0 {
                            continue;
                        }
                        let cold = self.air.at(
                            x as i32 / 2 + layer as i32 * 37,
                            (up as f32 * 0.8 - scroll) as i32,
                        );
                        let light = heat * body.sqrt() * (1.0 - v * 0.80).max(0.06)
                            - cold * cold * (0.10 + v * 0.34);
                        let here = &mut self.fire[row + x];
                        *here = here.max(light);
                    }
                }
            }
        }
    }

    fn step(&mut self, time: f32, bass: f32) {
        let (width, height) = self.grid;
        let tall = height as f32;
        let gust = (time * 0.61).sin() * 0.20 + self.draft * 0.34;
        let sway = |rise: usize| {
            let up = rise as f32;
            gust * (up / tall) * 1.5
                + (time * 3.1 - up * 0.16).sin() * (0.17 + bass * 0.10)
                + (time * 1.3 - up * 0.060).sin() * 0.13
        };
        let air = &self.air;
        let scroll = (time * 33.0) as i32;
        // Currents that pull the flames apart and together again.
        let curl = |col: usize, rise: usize| {
            let (x, y) = (col as i32 + 17, rise as i32 - scroll);
            (air.at(x, y) - air.at(x + 5, y)) * 0.85
        };
        if self.wisps.alive || !self.embers.is_empty() {
            self.wisps.next[..width].fill(0.0);
            let scroll = (time * 38.0) as i32;
            self.wisps.rise(
                (width, height),
                |col, rise| sway(rise) * 1.35 + curl(col, rise),
                |col, rise| {
                    let cold = air.at(col as i32 * 2 + 31, (rise as i32 - scroll) * 2);
                    0.016 + cold * cold * 0.115
                },
            );
            self.wisps.alive = false;
            for ember in &self.embers {
                let left = 1.0 - ember.age / ember.life;
                let up = ember.age * 9.0;
                self.wisps.warm(
                    (width, height),
                    (ember.at.0, ember.at.1 + up),
                    ember.size * (0.55 + left * 0.45),
                    0.55 + left * 0.55,
                );
            }
            self.wisps.alive |= self.wisps.next.iter().any(|&heat| heat > 0.05);
            self.wisps.swap();
            if !self.wisps.alive {
                self.wisps.heat.fill(0.0);
                self.wisps.next.fill(0.0);
            }
        }
    }

    fn paint(&self, f: &mut Frame) {
        let (width, height) = self.grid;
        let mix = self.remainder / STEP;
        let inks = BANDS.map(|(_, place)| flow(place));
        let wide = (f.w * 2) as usize;
        let mut upper: Vec<Ink> = vec![INK; wide];
        let mut lower = upper.clone();
        let lit = self.wisps.alive;
        let across = f.w as usize + 1;
        let wisp = |i: usize| lerp(self.wisps.next[i], self.wisps.heat[i], mix);
        let sample = |rise: usize, out: &mut [Ink]| {
            let row = rise.min(height - 1) * width;
            let fire = &self.fire[rise * across..(rise + 1) * across];
            for (x, ink) in out.iter_mut().enumerate() {
                let (col, t) = (x / 2, 0.25 + (x % 2) as f32 * 0.5);
                let mut heat = lerp(fire[col], fire[col + 1], t);
                if lit {
                    let at = (x as f32 * 0.5 + 4.25) * 0.5;
                    let col = at as usize;
                    let other = (col + 1).min(width - 1);
                    let wisp = lerp(wisp(row + col), wisp(row + other), at.fract());
                    // Two flames that meet burn hotter than either.
                    heat = heat.max(wisp) + heat.min(wisp) * 0.35;
                }
                let band = BANDS.iter().take_while(|(limit, _)| heat >= *limit).count();
                *ink = if band == 0 { INK } else { inks[band - 1] };
            }
        };
        for y in 0..f.h {
            let rise = (f.h - 1 - y) as usize * 2;
            sample(rise + 1, &mut upper);
            sample(rise, &mut lower);
            for x in 0..f.w {
                let i = x as usize * 2;
                let four = [upper[i], upper[i + 1], lower[i], lower[i + 1]];
                if four != [INK; 4] {
                    f.set(x, y, quarters(four));
                }
            }
        }
    }

    /// Sparks leave the flames and wander off on the hot air.
    fn fly(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.due += ctx.dt * f.w as f32 * (0.085 + ctx.audio.beat * 0.30);
        while self.due >= 1.0 {
            self.due -= 1.0;
            let (a, b, c) = (self.rng.unit(), self.rng.unit(), self.rng.unit());
            let at = (a * f.w as f32, f.h as f32 * (1.9 - b * 0.9));
            let life = 1.3 + c * 2.2;
            self.sparks
                .throw(at, ((b - 0.5) * 9.0, -9.0 - c * 13.0), life);
        }
        self.sparks.fly(ctx.dt, -5.0, 0.75);
        let (time, draft) = (ctx.time, self.draft);
        for spark in self.sparks.each() {
            let wander = (time * (1.7 + spark.chance(1) * 2.0) + spark.chance(2) * 6.3).sin();
            spark.at.0 += (wander * 7.0 + draft * 9.0) * ctx.dt;
        }
        self.sparks.draw(f, |spark| {
            let left = 1.0 - spark.age / spark.life;
            let flicker = (hash(spark.seed ^ (time * 15.0) as u32) & 63) as f32 / 255.0;
            flow((0.34 + left * 0.62 - flicker).max(0.2))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    /// Play a second with the pointer on a path, then count what burns high up
    /// where the flames themselves never reach.
    fn play(path: impl Fn(usize) -> Option<(i32, i32)>, click: bool, ticks: usize) -> f32 {
        let config = Config::default();
        let mut scene = Inferno::new(7);
        let mut frame = Frame::new(100, 40);
        for tick in 0..ticks {
            frame.clear();
            scene.draw(
                &mut frame,
                &SceneFrame {
                    dt: 1.0 / 60.0,
                    time: tick as f32 / 60.0,
                    config: &config,
                    audio: Signal::default(),
                    mouse: path(tick),
                    click: (click && tick == 20).then_some((50, 9)),
                },
            );
        }
        let (width, height) = scene.grid;
        scene.wisps.heat[width * height / 2..].iter().sum()
    }

    #[test]
    fn a_moving_pointer_leaves_a_trail_of_fire_that_burns_out() {
        let sweep = |tick: usize| (tick < 30).then_some((20 + tick as i32 * 2, 10));
        let burning = play(sweep, false, 34);
        assert!(burning > 30.0, "only {burning}");
        let held = play(|_| Some((50, 10)), false, 34);
        assert!(held > 1.0 && held < burning * 0.6, "{held} held");
        assert_eq!(play(sweep, false, 200), 0.0);
        assert_eq!(play(|_| None, false, 34), 0.0);
    }

    #[test]
    fn a_click_sets_the_air_alight() {
        assert!(play(|_| None, true, 26) > 30.0);
    }
}
