use super::{Rng, SceneFrame, hash};
use crate::{terminal::Frame, theme::shade};

struct Stream {
    x: i32,
    head: f32,
    speed: f32,
    length: i32,
    depth: f32,
    code: u32,
}

pub struct Rain {
    streams: Vec<Stream>,
    dims: (i32, i32),
    rng: Rng,
}

impl Rain {
    pub fn new(seed: u32) -> Self {
        Self {
            streams: Vec::new(),
            dims: (0, 0),
            rng: Rng::new(seed),
        }
    }

    fn stream(&mut self, x: i32, height: i32, initial: bool) -> Stream {
        let depth = 0.3 + self.rng.unit() * 0.7;
        Stream {
            x,
            head: if initial {
                self.rng.unit() * height as f32
            } else {
                -self.rng.unit() * height as f32 * 0.6
            },
            speed: (4.0 + self.rng.unit() * 15.0) * depth,
            length: (3 + (height as f32 * (0.12 + self.rng.unit() * 0.52) * depth) as i32).min(38),
            depth,
            code: self.rng.next(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, quiet: bool) {
        if self.dims != (f.w, f.h) {
            self.dims = (f.w, f.h);
            self.streams.clear();
            for x in 0..f.w {
                let stream = self.stream(x, f.h, true);
                self.streams.push(stream);
            }
        }
        if quiet && f.w > 44 && f.h > 13 {
            let line = shade(3, 0.01);
            for y in (2..f.h).step_by(5) {
                for x in (3..f.w).step_by(9) {
                    f.put(x, y, '+', line);
                }
            }
        }

        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let density = if quiet {
            0.24 + intensity * 0.12
        } else {
            0.52 + intensity * 0.5
        };
        // Tall grids already produce longer trails. Thin the streams before flooding the PTY.
        let coverage = (5_200.0 / (f.w * f.h) as f32).min(1.0).powf(0.87);
        let density = density * coverage;
        let speed = 0.64 + intensity * 0.85 + ctx.audio.bass * 0.64;
        let flicker = (ctx.time * 8.0) as u32;
        let glyphs = b"01+.:/<>[]{}*#=XA37";
        for index in 0..self.streams.len() {
            let stream = &mut self.streams[index];
            stream.head += ctx.dt * stream.speed * speed * if quiet { 0.58 } else { 1.0 };
            if stream.head as i32 - stream.length > f.h {
                let x = stream.x;
                self.streams[index] = self.stream(x, f.h, false);
            }
            let stream = &self.streams[index];
            let gate = (hash(stream.x as u32) & 255) as f32 / 255.0;
            if gate > density + ctx.audio.energy * 0.2 * coverage {
                continue;
            }
            let head = stream.head.floor() as i32;
            for y in (head - stream.length + 1).max(0)..=head.min(f.h - 1) {
                let trail = (head - y) as f32 / stream.length as f32;
                let key = hash(stream.code ^ y as u32);
                let glitch =
                    (key & 63) < (3 + (ctx.audio.treble * 10.0) as u32) && flicker % 11 <= 1;
                let glyph = if glitch {
                    glyphs[hash(key ^ flicker) as usize % glyphs.len()]
                } else {
                    glyphs[key as usize % glyphs.len()]
                } as char;
                let light = (1.0 - trail) * stream.depth;
                let scatter = ctx
                    .mouse
                    .is_some_and(|(x, row)| (x - stream.x).abs() <= 3 && (row - y).abs() <= 2);
                let lane = if quiet {
                    1
                } else if y == head {
                    4
                } else if glitch {
                    2
                } else if stream.depth > 0.7 {
                    0
                } else {
                    1
                };
                let brightness = if quiet {
                    light * 0.25
                } else {
                    light * (0.75 + ctx.audio.energy * 0.24 + ctx.audio.mids * 0.09)
                        + ctx.audio.beat * 0.12
                };
                f.put(
                    stream.x,
                    y,
                    glyph,
                    shade(lane, brightness + f32::from(scatter) * 0.24),
                );
            }
        }
    }
}
