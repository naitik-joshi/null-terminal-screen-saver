//! For Pink Floyd. White light enters a glass prism and leaves as six bands
//! that carry the music, with a heartbeat running down the beam.

use crate::{
    audio::BANDS,
    canvas::{
        Picture, Point, Rgb, View, add, blend, cloud, disc, ease, hex, lerp, polygon, segment,
        smooth, strata,
    },
    terminal::Frame,
    theme::{INK, Ink, Scheme, tone},
};

use super::{Piece, SceneFrame};

const WHITE: usize = 6;
/// Frequency bands for each colour.
const PER: usize = BANDS / 6;
const BACKDROP: u32 = 0x05060b;

pub fn scheme() -> Scheme {
    Scheme::custom(
        BACKDROP,
        [0xa9c7ea, 0xff6a5c, 0xffc24d, 0x6f8fd8, 0xf1f5fb],
        &[
            (0x16060a, 0xff4d4f),
            (0x170c06, 0xff9838),
            (0x171306, 0xffe052),
            (0x07140c, 0x52dd7c),
            (0x06101c, 0x3fa4ff),
            (0x0e081c, 0x9c62ff),
            (0x05060b, 0xffffff),
            (0x05060b, 0xa6c8ee),
            (0x05060b, 0x2f4468),
        ],
    )
}

/// The front face and how far back the other one is.
const FRONT: [Point; 3] = [(-3.0, -27.0), (-31.0, 21.0), (25.0, 21.0)];
const DEEP: Point = (10.0, -6.0);
const ENTRY: f32 = 0.54;
const EXIT: [f32; 2] = [0.43, 0.62];

pub struct Prism {
    picture: Picture,
    tilt: f32,
    levels: [f32; 6],
    pulses: Vec<f32>,
    beat: f32,
}

/// The dark side of a moon, far behind, with the sun only just on its rim.
const MOON: (Point, f32) = ((-8.0, -5.0), 37.0);
const FLOOR: f32 = 22.0;

/// The table keeps a faint copy of the glass.
fn scene(p: Point) -> Rgb {
    if p.1 < FLOOR {
        return glass(p);
    }
    let deep = p.1 - FLOOR;
    let copy = glass((p.0, FLOOR - 0.6 - deep * 1.25));
    blend(hex(BACKDROP), copy, 0.34 * (1.0 - deep / 17.0).max(0.0))
}

fn glass(p: Point) -> Rgb {
    let back = FRONT.map(|(x, y)| (x + DEEP.0, y + DEEP.1));
    let side = [FRONT[0], back[0], back[2], FRONT[2]];
    let edge = hex(0xa6c8ee);
    let mut color = hex(BACKDROP);
    let moon = disc(p, MOON.0, MOON.1);
    if moon < 0.0 {
        let lit = (p.0 - MOON.0.0) * -0.62 + (p.1 - MOON.0.1) * -0.78;
        let rim = (moon / 1.5).exp() * smooth(6.0, 34.0, lit);
        let seas = cloud(p.0 * 0.06 + 3.0, p.1 * 0.06, 3);
        let earth = smooth(-20.0, 40.0, lit) * (0.10 + seas * 0.10);
        color = add(color, hex(0x54739f), earth * 0.55 + rim * 0.62);
    }
    if polygon(p, &side) < 0.0 {
        let t = smooth(-30.0, 22.0, p.1);
        color = blend(hex(0x0c121d), hex(0x1a2740), t);
    }
    let front = polygon(p, &FRONT);
    if front < 0.0 {
        let t = smooth(-20.0, 21.0, p.1);
        color = blend(hex(0x080c14), hex(0x1d2c47), t * t);
        color = add(color, edge, (front / 1.5).exp() * 0.24);
    }
    let line = |a: Point, b: Point, width: f32| smooth(width, width * 0.35, segment(p, a, b));
    let far = line(back[0], back[2], 0.8).max(line(FRONT[2], back[2], 0.8));
    let far = far.max(line(FRONT[0], back[0], 0.8));
    let near = (0..3)
        .map(|i| line(FRONT[i], FRONT[(i + 1) % 3], 1.1))
        .fold(0.0, f32::max);
    color = blend(color, hex(0x54739f), far * 0.9);
    blend(color, edge, near)
}

impl Prism {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            picture: Picture::new(scheme),
            tilt: 0.0,
            levels: [0.0; 6],
            pulses: Vec::new(),
            beat: 0.0,
        }
    }
}

fn along(a: Point, b: Point, t: f32) -> Point {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}

impl Piece for Prism {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.picture.show(f, &view, scene);

        let aim = ctx
            .mouse
            .map_or(0.0, |at| (view.cell(at).1 / 40.0).clamp(-1.0, 1.0));
        self.tilt = ease(self.tilt, aim, 3.0, ctx.dt);
        for (band, level) in self.levels.iter_mut().enumerate() {
            let heard = ctx.audio.bands[band * PER..(band + 1) * PER]
                .iter()
                .sum::<f32>()
                / PER as f32;
            let rate = if heard > *level { 16.0 } else { 5.0 };
            *level = ease(*level, heard, rate, ctx.dt);
        }
        // Lub-dub, a little over once a second, and quicker when it is loud.
        let left = view.left();
        let before = self.beat;
        self.beat += ctx.dt * (0.86 + ctx.audio.energy * 0.35);
        for knock in [0.0, 0.24] {
            if (before - knock).floor() < (self.beat - knock).floor() {
                self.pulses.push(0.0);
            }
        }
        if ctx.click.is_some() {
            self.pulses.extend([0.0, -0.06, -0.12]);
        }
        for age in &mut self.pulses {
            *age += ctx.dt;
        }
        let right = -left;
        self.pulses.retain(|age| left + age * 95.0 < right + 30.0);
        let pulse = |x: f32| {
            self.pulses
                .iter()
                .map(|age| (1.0 - ((x - left - age * 95.0) / 16.0).abs()).max(0.0))
                .fold(0.0, f32::max)
        };

        let entry = along(FRONT[0], FRONT[1], ENTRY + self.tilt * 0.10);
        let exits: [Point; 7] = std::array::from_fn(|j| {
            let t = lerp(EXIT[0], EXIT[1], j as f32 / 6.0) - self.tilt * 0.07;
            along(FRONT[0], FRONT[2], t)
        });
        let slope = -0.17 - self.tilt * 0.22;
        let time = ctx.time;
        // Where the line between two bands runs, with the sound riding on it.
        let border = |j: usize, x: f32| {
            let (ex, ey) = exits[j];
            let away = (x - ex).max(0.0);
            let level = (self.levels[j.min(5)] + self.levels[j.saturating_sub(1)]) * 0.5;
            let swell = (away / 60.0).min(1.3) * (0.45 + level * 7.0);
            let wave = (x * 0.145 - time * 3.1 + j as f32 * 0.85).sin();
            ey + away * (-0.045 + j as f32 * 0.057 - self.tilt * 0.16) + wave * swell
        };
        let steps = |light: f32| (light.min(1.0) * 14.0).round() / 14.0;
        let row = |y: f32| view.row(y);
        for col in 0..f.w {
            let x = view.local(col as f32 + 0.5, 0.0).0;
            let glow = pulse(x);
            if x < entry.0 {
                let y = entry.1 - (x - entry.0) * slope;
                let core = 0.62 + glow * 0.5;
                let halo = core + 0.9 + glow * 1.1;
                let dim = tone(WHITE, steps(0.20 + glow * 0.15));
                let layers = [
                    (row(y - halo), dim),
                    (row(y - core), tone(WHITE, 1.0)),
                    (row(y + core), dim),
                    (row(y + halo), INK),
                ];
                strata(f, col, &layers);
                continue;
            }
            // Inside the glass the colours have only begun to part.
            let mut layers: [(f32, Ink); 7] = [(0.0, INK); 7];
            if x < exits[0].0 - 0.8 {
                let t = (x - entry.0) / (exits[0].0 - entry.0);
                for (j, layer) in layers.iter_mut().enumerate() {
                    let y = lerp(entry.1, exits[j].1, t) + (j as f32 - 3.0) * 0.12;
                    let light = lerp(0.95, 0.52, t) + glow * 0.4;
                    let ink = if t < 0.30 {
                        tone(WHITE, steps(light))
                    } else {
                        tone(j, steps(light))
                    };
                    *layer = (row(y), if j == 6 { INK } else { ink });
                }
            } else {
                for (j, layer) in layers.iter_mut().enumerate() {
                    let light =
                        0.74 + pulse(x - j as f32 * 2.2) * 0.26 + self.levels[j.min(5)] * 0.2;
                    let ink = if j == 6 { INK } else { tone(j, steps(light)) };
                    *layer = (row(border(j, x)), ink);
                }
            }
            // Never let a wave fold one band over the next.
            for j in 1..7 {
                layers[j].0 = layers[j].0.max(layers[j - 1].0);
            }
            strata(f, col, &layers);
            // The middle band is where the heart shows up on the monitor.
            let trace = |x: f32| {
                let near = self.pulses.iter().map(|age| x - left - age * 95.0);
                let near = near.min_by(|a, b| a.abs().total_cmp(&b.abs()));
                let d = near.unwrap_or(f32::MAX);
                let bump = |at: f32, wide: f32| (1.0 - ((d - at) / wide).abs()).max(0.0);
                let beat = bump(9.0, 2.6) * 1.4 - bump(3.0, 1.1) * 1.8 + bump(0.6, 1.5) * 8.6
                    - bump(-1.8, 1.2) * 4.2
                    + bump(-8.0, 3.2) * 2.2;
                let fade = smooth(26.0, 6.0, d.abs());
                let middle = (border(3, x) + border(4, x)) * 0.5;
                (middle - beat, fade)
            };
            if x > exits[6].0 {
                let ((a, fade), (b, _)) = (trace(x - 0.45), trace(x + 0.45));
                if fade > 0.05 {
                    let ink = tone(WHITE, steps(0.55 + fade * 0.45));
                    let (top, bottom) = (a.min(b) - 0.36, a.max(b) + 0.36);
                    strata(f, col, &[(row(top), ink), (row(bottom), INK)]);
                }
            }
        }
    }
}
