use super::{Rng, SceneFrame, hash};
use crate::{terminal::Frame, theme::shade};

struct Stream {
    x: i32,
    y: f32,
    speed: f32,
    length: i32,
    layer: usize,
    key: u32,
}

#[derive(Clone, Copy)]
struct Ripple {
    x: i32,
    y: i32,
    age: f32,
}

pub struct Rain {
    streams: Vec<Stream>,
    grid: (i32, i32),
    rng: Rng,
    surge: f32,
    tide: f32,
    pointer: Option<(i32, i32)>,
    ripple: Option<Ripple>,
}

impl Rain {
    pub fn new(seed: u32) -> Self {
        Self {
            streams: Vec::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            surge: 0.0,
            tide: 0.0,
            pointer: None,
            ripple: None,
        }
    }

    fn prepare(&mut self, w: i32, h: i32) {
        self.streams.clear();
        self.grid = (w, h);
        for x in 0..w {
            let position = x as f32 / w as f32;
            let curtain = ((position * 19.0).sin() * 0.5 + 0.5).powi(2);
            if self.rng.unit() > 0.37 + curtain * 0.34 {
                continue;
            }
            let layer = if self.rng.unit() < 0.42 {
                0
            } else if self.rng.unit() < 0.63 {
                1
            } else {
                2
            };
            let speed = 2.9 + layer as f32 * 3.7 + self.rng.unit() * (2.2 + layer as f32 * 2.5);
            let length =
                ((h as f32 * (0.21 + self.rng.unit() * 0.30 + layer as f32 * 0.05)) as i32).max(4);
            self.streams.push(Stream {
                x,
                y: self.rng.unit() * (h + length) as f32 - length as f32,
                speed,
                length,
                layer,
                key: self.rng.next(),
            });
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        if self.grid != (f.w, f.h) {
            self.prepare(f.w, f.h);
        }
        let intensity = f32::from(ctx.config.intensity) / 100.0;
        let bass = ctx.audio.bass.sqrt();
        let mids = ctx.audio.mids.sqrt();
        let treble = ctx.audio.treble.sqrt();
        self.surge = (self.surge - ctx.dt * 1.35)
            .max(ctx.audio.beat * 1.45)
            .clamp(0.0, 1.0);
        self.tide = (self.tide + ctx.dt * (0.34 + bass * 0.82)) % 1.0;
        if ctx.mouse != self.pointer {
            self.pointer = ctx.mouse;
            if let Some((x, y)) = ctx.mouse {
                self.ripple = Some(Ripple { x, y, age: 0.0 });
            }
        }
        if let Some(ripple) = &mut self.ripple {
            ripple.age += ctx.dt;
            if ripple.age > 0.72 {
                self.ripple = None;
            }
        }
        let speed = 0.68 + intensity * 0.85 + bass * 1.65 + self.surge * 0.72;
        let characters: [&[u8]; 3] = [b".:10+234", b"01KX7894<>", b"@M00127HX[{}]"];
        let shimmer = (ctx.time * 2.0) as u32;
        for stream in &mut self.streams {
            stream.y += ctx.dt * stream.speed * speed;
            if stream.y as i32 - stream.length > f.h {
                stream.y = -self.rng.unit() * (f.h as f32 * 0.73 + 3.0);
                stream.key = self.rng.next();
            }
            let head = stream.y.floor() as i32;
            let lane = usize::from(stream.layer < 2);
            let symbols = characters[stream.layer];
            let phase = (self.tide - stream.x as f32 / f.w as f32).rem_euclid(1.0);
            let front = (1.0 - (phase - 0.5).abs() * 5.5).max(0.0);
            let pulse = front * (mids * 0.62 + self.surge * 0.66);
            let extra = (front * mids * (f.h / 5) as f32) as i32;
            let length = stream.length + extra;
            let local = self.ripple.filter(|point| (point.x - stream.x).abs() <= 21);
            for y in (head - length + 1).max(0)..=head.min(f.h - 1) {
                let age = head - y;
                let tail = age as f32 / length as f32;
                let grain = hash(stream.key ^ (y as u32).wrapping_mul(65_537));
                if (stream.layer == 0 && age > 1 && grain.is_multiple_of(4))
                    || (tail > 0.84 && grain.is_multiple_of(3))
                {
                    continue;
                }
                let mut shift = 0;
                let mut gleam = 0.0;
                if let Some(point) = local {
                    let x = (stream.x - point.x).abs() as f32 * 0.6;
                    let dist = x + (y - point.y).abs() as f32;
                    let wave = (1.0 - (dist - point.age * 23.0).abs() * 0.40).max(0.0);
                    gleam = wave * (1.0 - point.age / 0.72);
                    shift = (gleam * 3.6).round() as i32 * if stream.x < point.x { -1 } else { 1 };
                }
                let leading = age == 0;
                let change = treble > 0.23 && pulse > 0.25 && grain % 11 == shimmer % 11;
                let key = if change { hash(grain ^ shimmer) } else { grain };
                let glyph = if leading && stream.layer == 2 && !ctx.config.ascii {
                    if stream.y.rem_euclid(1.0) < 0.49 {
                        '◈'
                    } else {
                        '╵'
                    }
                } else if stream.layer == 0 && tail > 0.38 {
                    if ctx.config.ascii { '.' } else { '·' }
                } else {
                    symbols[key as usize % symbols.len()] as char
                };
                let level = if age <= 1 {
                    [0.38, 0.70, 0.96][stream.layer]
                } else {
                    let falloff = (1.0 - tail).powi(2);
                    (0.07 + falloff * 0.60) * (0.64 + stream.layer as f32 * 0.19)
                };
                let accent = if leading && (stream.layer == 2 || pulse > 0.38) {
                    4
                } else if pulse > 0.48 && tail < 0.52 {
                    2
                } else {
                    lane
                };
                f.put(
                    stream.x + shift,
                    y,
                    glyph,
                    shade(accent, level + pulse * (0.61 - tail * 0.28) + gleam * 0.34),
                );
            }
        }
    }
}
