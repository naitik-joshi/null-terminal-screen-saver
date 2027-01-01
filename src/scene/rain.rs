use super::{Rng, SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{Ink, RAMP, shade},
};

// Rain's simulation uses row units on both axes.
const CELL_WIDTH: f32 = 0.52;

struct Stream {
    x: i32,
    y: f32,
    speed: f32,
    length: i32,
    layer: usize,
    key: u32,
    tones: Vec<Ink>,
    trail: Vec<f32>,
    motion: Option<Motion>,
}

#[derive(Clone, Copy)]
struct Motion {
    offset: f32,
    vx: f32,
    vy: f32,
}

#[derive(Clone, Copy)]
struct Obstacle {
    x: f32,
    y: f32,
    radius: f32,
}

impl Stream {
    fn advance(&mut self, dt: f32, fall: f32, obstacle: Option<Obstacle>) {
        let lane = self.x as f32 * CELL_WIDTH;
        let old = self.y;
        let old_offset = self.motion.map_or(0.0, |motion| motion.offset);
        let obstacle = obstacle.filter(|disc| {
            self.layer != 0
                && (lane + old_offset - disc.x).abs() < disc.radius + 1.5
                && self.y >= disc.y - disc.radius - fall * dt - 1.2
                && self.y <= disc.y + disc.radius + 1.1
        });

        if obstacle.is_some() || self.motion.is_some() {
            let motion = self.motion.get_or_insert(Motion {
                offset: 0.0,
                vx: 0.0,
                vy: fall,
            });
            let steps = (dt * 100.0).ceil().max(1.0) as u32;
            let step = dt / steps as f32;
            for _ in 0..steps {
                motion.vy += (fall - motion.vy) * step * 5.6;
                if obstacle.is_none() {
                    // Drag removes lateral momentum and a weak restoring force
                    // guides the head back to its column downstream.
                    motion.vx -= (motion.vx * 3.3 + motion.offset * 2.1) * step;
                } else {
                    motion.vx *= 1.0 - step * 1.05;
                }
                let mut x = lane + motion.offset + motion.vx * step;
                let mut y = self.y + motion.vy * step;
                if let Some(disc) = obstacle {
                    let mut dx = x - disc.x;
                    let dy = y - disc.y;
                    // A tiny initial bias separates the two flows at the apex.
                    if dy < 0.0 && dx.abs() < 0.13 {
                        dx = if self.key & 1 == 0 { -0.13 } else { 0.13 };
                    }
                    let distance2 = dx * dx + dy * dy;
                    if distance2 < disc.radius * disc.radius {
                        let (nx, ny) = if distance2 > 0.0001 {
                            let inverse = distance2.sqrt().recip();
                            (dx * inverse, dy * inverse)
                        } else {
                            (1.0, 0.0)
                        };
                        x = disc.x + nx * disc.radius;
                        y = disc.y + ny * disc.radius;
                        let toward = (motion.vx * nx + motion.vy * ny).min(0.0);
                        motion.vx -= nx * toward;
                        motion.vy -= ny * toward;
                        // Gravity along the circle accelerates the sliding head
                        // away from the stagnation point without a random kick.
                        motion.vx -= nx * ny * fall * step * 4.1;
                    }
                }
                motion.offset = x - lane;
                self.y = y;
            }
            if obstacle.is_none()
                && motion.offset.abs() < 0.07
                && motion.vx.abs() < 0.20
                && (motion.vy - fall).abs() < 0.30
            {
                self.motion = None;
            }
        } else {
            self.y += dt * fall;
        }
        let offset = self.motion.map_or(0.0, |motion| motion.offset);
        let first = (old.floor() as i32 + 1).max(0);
        let last = (self.y.floor() as i32).min(self.trail.len() as i32 - 1);
        if first <= last {
            let inv = (self.y - old).recip();
            for row in first..=last {
                self.trail[row as usize] =
                    (old_offset + (offset - old_offset) * (row as f32 - old) * inv) / CELL_WIDTH;
            }
        }
    }
}

pub struct Rain {
    streams: Vec<Stream>,
    grid: (i32, i32),
    rng: Rng,
    surge: f32,
    tide: f32,
}

impl Rain {
    pub fn new(seed: u32) -> Self {
        Self {
            streams: Vec::new(),
            grid: (0, 0),
            rng: Rng::new(seed),
            surge: 0.0,
            tide: 0.0,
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
                trail: vec![0.0; h as usize],
                motion: None,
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
                trail: vec![0.0; h as usize],
                motion: None,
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
        let obstacle = ctx.mouse.map(|(x, y)| Obstacle {
            x: x as f32 * CELL_WIDTH,
            y: y as f32,
            radius: (f.h as f32 * 0.106).clamp(2.65, 5.5),
        });
        let speed = 0.68 + intensity * 0.85 + bass * 1.65 + self.surge * 0.72;
        let characters: [&[u8]; 3] = [b".:10+234", b"01KX7894<>", b"@M00127HX[{}]"];
        let shimmer = (ctx.time * 2.0) as u32;
        for stream in &mut self.streams {
            stream.advance(ctx.dt, stream.speed * speed, obstacle);
            if stream.y as i32 - stream.length > f.h {
                stream.y = -self.rng.unit() * (f.h as f32 * 0.41 + 3.0);
                stream.key = self.rng.next();
                stream.trail.fill(0.0);
                stream.motion = None;
            }
            let head = stream.y.floor() as i32;
            let lane = usize::from(stream.layer < 2);
            let symbols = characters[stream.layer];
            let phase = (self.tide - stream.x as f32 / f.w as f32).rem_euclid(1.0);
            let front = (1.0 - (phase - 0.5).abs() * 5.5).max(0.0);
            let pulse = front * (mids * 0.62 + self.surge * 0.66);
            let extra = (front * mids * (f.h / 9) as f32) as i32;
            let length = stream.length + extra;
            for y in (head - length + 1).max(0)..=head.min(f.h - 1) {
                let age = head - y;
                let tail = age as f32 / length as f32;
                let grain = hash(stream.key ^ (y as u32).wrapping_mul(65_537));
                if (stream.layer == 0 && age > 1 && grain.is_multiple_of(4))
                    || (tail > 0.84 && grain.is_multiple_of(3))
                {
                    continue;
                }
                let leading = age == 0;
                let bend = if leading {
                    stream
                        .motion
                        .map_or(0.0, |motion| motion.offset / CELL_WIDTH)
                } else {
                    stream.trail[y as usize]
                };
                let gleam = (bend.abs() * 0.12).min(0.72) * (1.0 - tail * 0.65);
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
                let accent = if gleam > 0.49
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
                    && (*last - 1) / RAMP as Ink == (ink - 1) / RAMP as Ink
                    && (f32::from((*last - 1) % RAMP as Ink) - light * 23.0).abs() < 1.7;
                if !keep {
                    *last = ink;
                }
                f.put(stream.x + bend.round() as i32, y, glyph, *last);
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
        for tick in 0..360 {
            let mut ctx = SceneFrame {
                config: &config,
                audio: Signal::default(),
                time: tick as f32 / 60.0,
                dt: 1.0 / 60.0,
                mouse: None,
                click: None,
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
        assert!(
            interactive
                .streams
                .iter()
                .all(|stream| stream.motion.is_none())
        );
    }

    #[test]
    fn stream_slides_around_the_circle_and_records_its_wake() {
        let mut stream = Stream {
            x: 21,
            y: 0.0,
            speed: 12.0,
            length: 20,
            layer: 2,
            key: 1,
            tones: vec![0; 60],
            trail: vec![0.0; 60],
            motion: None,
        };
        let obstacle = Obstacle {
            x: 20.0 * CELL_WIDTH,
            y: 12.0,
            radius: 4.0,
        };
        for _ in 0..210 {
            stream.advance(1.0 / 60.0, 12.0, Some(obstacle));
            if let Some(motion) = stream.motion {
                let x = stream.x as f32 * CELL_WIDTH + motion.offset - obstacle.x;
                let y = stream.y - obstacle.y;
                assert!(x * x + y * y >= 15.99);
            }
        }
        assert!(stream.y > 22.0);
        assert!(stream.trail[12].abs() > 4.0);
        assert!(stream.trail[8].abs() < stream.trail[12].abs());
    }
}
