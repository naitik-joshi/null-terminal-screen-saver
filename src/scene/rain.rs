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

pub struct Rain {
    streams: Vec<Stream>,
    grid: (i32, i32, bool),
    rng: Rng,
    surge: f32,
}

impl Rain {
    pub fn new(seed: u32) -> Self {
        Self {
            streams: Vec::new(),
            grid: (0, 0, false),
            rng: Rng::new(seed),
            surge: 0.0,
        }
    }

    fn prepare(&mut self, w: i32, h: i32, quiet: bool) {
        self.streams.clear();
        self.grid = (w, h, quiet);
        for x in 0..w {
            let position = x as f32 / w as f32;
            let curtain = ((position * 19.0).sin() * 0.5 + 0.5).powi(2);
            let likelihood = if quiet {
                0.17 + curtain * 0.20
            } else {
                0.37 + curtain * 0.34
            };
            if self.rng.unit() > likelihood {
                continue;
            }
            let layer = if quiet || self.rng.unit() < 0.42 {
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

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, quiet: bool) {
        if self.grid != (f.w, f.h, quiet) {
            self.prepare(f.w, f.h, quiet);
        }
        if quiet && f.w > 44 && f.h > 13 {
            let glyph = if ctx.config.ascii { '+' } else { '┼' };
            for y in (3..f.h).step_by(6) {
                for x in (4..f.w).step_by(12) {
                    f.put(x, y, glyph, shade(3, 0.035));
                }
            }
        }
        let intensity = f32::from(ctx.config.intensity) / 100.0;
        self.surge = (self.surge * (1.0 - ctx.dt * 2.6).max(0.0)).max(ctx.audio.beat);
        let speed = (0.68 + intensity * 0.85 + ctx.audio.bass * 0.64 + self.surge * 0.39)
            * if quiet { 0.68 } else { 1.0 };
        let beat = (ctx.time * 3.8) as u32;
        let characters: [&[u8]; 3] = [b".:10+234", b"01KX7894<>", b"@M00127HX[{}]"];
        for stream in &mut self.streams {
            stream.y += ctx.dt * stream.speed * speed;
            if stream.y as i32 - stream.length > f.h {
                stream.y = -self.rng.unit() * (f.h as f32 * 0.73 + 3.0);
                stream.key = self.rng.next();
            }
            let head = stream.y.floor() as i32;
            let lane = usize::from(stream.layer < 2);
            let symbols = characters[stream.layer];
            let traveling = (ctx.time * 1.3 + stream.x as f32 * 0.028).fract();
            let pulse = (1.0 - (traveling - 0.5).abs() * 7.0).max(0.0) * self.surge;

            for y in (head - stream.length + 1).max(0)..=head.min(f.h - 1) {
                let age = head - y;
                let tail = age as f32 / stream.length as f32;
                let grain = hash(stream.key ^ (y as u32).wrapping_mul(65_537));
                if (stream.layer == 0 && age > 1 && grain.is_multiple_of(4))
                    || (tail > 0.76 && grain.is_multiple_of(3))
                {
                    continue;
                }
                let wave = grain % 17 == beat % 17 && age > 0 && tail < 0.62;
                let key = if wave {
                    hash(grain ^ (beat / 3))
                } else {
                    grain
                };
                let glyph = if stream.layer == 0 && (tail > 0.38 || quiet && key % 3 == 0) {
                    if ctx.config.ascii { '.' } else { '·' }
                } else if age == 0 && stream.layer == 2 && !ctx.config.ascii {
                    '◈'
                } else {
                    symbols[key as usize % symbols.len()] as char
                };
                let color = if quiet {
                    if age <= 2 {
                        0.20
                    } else if tail < 0.55 {
                        0.10
                    } else {
                        0.035
                    }
                } else if age <= 1 {
                    [0.38, 0.70, 0.96][stream.layer]
                } else {
                    let profile = if tail < 0.22 {
                        0.59
                    } else if tail < 0.52 {
                        0.40
                    } else if tail < 0.78 {
                        0.23
                    } else {
                        0.105
                    };
                    profile * (0.64 + stream.layer as f32 * 0.19)
                };
                let pointer = ctx
                    .mouse
                    .is_some_and(|(x, row)| (x - stream.x).abs() < 3 && (row - y).abs() < 3);
                let leading = stream.layer == 2 && age == 0;
                f.put(
                    stream.x,
                    y,
                    glyph,
                    shade(
                        if leading { 4 } else { lane },
                        color + pulse * 0.23 + ctx.audio.treble * 0.085 + f32::from(pointer) * 0.20,
                    ),
                );
            }
        }
    }
}
