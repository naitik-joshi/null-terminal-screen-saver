use super::{Rng, SceneFrame, hash};
use crate::{terminal::Frame, theme::shade};

struct Stream {
    x: i32,
    y: f32,
    speed: f32,
    length: i32,
    layer: usize,
    key: u32,
    tones: Vec<u8>,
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
            if self.rng.unit() > 0.59 + curtain * 0.31 {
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
                ((h as f32 * (0.26 + self.rng.unit() * 0.29 + layer as f32 * 0.09)) as i32).max(4);
            self.streams.push(Stream {
                x,
                y: self.rng.unit() * (h + length) as f32 - length as f32,
                speed,
                length,
                layer,
                key: self.rng.next(),
                tones: vec![0; h as usize],
            });
        }
        // A slow, staggered back curtain fills the long quiet stretches. Its
        // dim, stationary glyphs survive many draws between head movements.
        for x in (1..w).step_by(4) {
            let length = (h / 3 + (self.rng.unit() * h as f32 * 0.24) as i32).max(4);
            self.streams.push(Stream {
                x: (x + (self.rng.next() % 3) as i32).min(w - 1),
                y: self.rng.unit() * (h + length) as f32,
                speed: 1.6 + self.rng.unit() * 1.7,
                length,
                layer: 0,
                key: self.rng.next(),
                tones: vec![0; h as usize],
            });
        }
        self.streams.sort_by_key(|s| s.layer);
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
            if ripple.age > 1.25 {
                self.ripple = None;
            }
        }
        let speed = 0.68 + intensity * 0.85 + bass * 1.65 + self.surge * 0.72;
        let characters: [&[u8]; 3] = [b".:10+234", b"01KX7894<>", b"@M00127HX[{}]"];
        let shimmer = (ctx.time * 2.0) as u32;
        for stream in &mut self.streams {
            stream.y += ctx.dt * stream.speed * speed;
            if stream.y as i32 - stream.length > f.h {
                stream.y = -self.rng.unit() * (f.h as f32 * 0.41 + 3.0);
                stream.key = self.rng.next();
            }
            let head = stream.y.floor() as i32;
            let lane = usize::from(stream.layer < 2);
            let symbols = characters[stream.layer];
            let phase = (self.tide - stream.x as f32 / f.w as f32).rem_euclid(1.0);
            let front = (1.0 - (phase - 0.5).abs() * 5.5).max(0.0);
            let pulse = front * (mids * 0.62 + self.surge * 0.66);
            let extra = (front * mids * (f.h / 9) as f32) as i32;
            let length = stream.length + extra;
            let local = self.ripple.filter(|point| (point.x - stream.x).abs() <= 34);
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
                    let dy = (y - point.y) as f32;
                    let dist = (x * x + dy * dy).sqrt();
                    let decay = 1.0 - point.age / 1.25;
                    let wave = (1.0 - (dist - point.age * 17.0).abs() * 0.32).max(0.0);
                    let pocket = (1.0 - dist / 10.0).max(0.0);
                    gleam = (wave * 0.78 + pocket * 0.66).min(1.0) * decay;
                    let bend =
                        (pocket * 8.5 + wave * 3.2) * decay * (0.64 + stream.layer as f32 * 0.28);
                    shift = bend.round() as i32 * if stream.x < point.x { -1 } else { 1 };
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
                // Keep the musical crest near each stream head. The low-energy
                // trail holds a pigment until light crosses a visible step.
                let crest = (1.0 - age as f32 / (3.0 + stream.layer as f32 * 1.6)).max(0.0);
                let accent = if gleam > 0.53
                    || leading && (stream.layer == 2 || pulse > 0.38 || treble > 0.55)
                {
                    4
                } else if pulse > 0.48 && crest > 0.12 {
                    2
                } else {
                    lane
                };
                let light = (level + pulse * crest * 0.70 + gleam * 0.60).clamp(0.0, 1.0);
                let last = &mut stream.tones[y as usize];
                let ink = shade(accent, light);
                let keep = *last > 0
                    && (*last - 1) / 12 == (ink - 1) / 12
                    && (f32::from((*last - 1) % 12) - light * 11.0).abs() < 0.88;
                if !keep {
                    *last = ink;
                }
                f.put(stream.x + shift, y, glyph, *last);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    #[test]
    fn pointer_bends_streams_locally_and_recovers_after_release() {
        let mut baseline = Rain::new(47);
        let mut interactive = Rain::new(47);
        let config = Config::default();
        let mut a = Frame::new(110, 34);
        let mut b = Frame::new(110, 34);
        let mut disturbed = false;
        for tick in 0..200 {
            let mut ctx = SceneFrame {
                config: &config,
                audio: Signal::default(),
                time: tick as f32 / 60.0,
                dt: 1.0 / 60.0,
                mouse: None,
            };
            a.clear();
            b.clear();
            baseline.draw(&mut a, &ctx);
            if (25..50).contains(&tick) {
                ctx.mouse = Some((40 + (tick - 25) / 2, 19));
            }
            interactive.draw(&mut b, &ctx);
            if tick < 25 {
                assert!(a.same_cells(&b));
            }
            if (25..70).contains(&tick) {
                disturbed |= !a.same_cells(&b);
            }
        }
        assert!(disturbed);
        assert!(interactive.ripple.is_none());
        assert!(a.same_cells(&b));
    }
}
