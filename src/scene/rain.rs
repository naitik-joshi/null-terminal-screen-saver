use super::{Rng, SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{Ink, shade},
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

/// A ring spreading across the pool where a drop landed.
struct Ripple {
    x: f32,
    depth: f32,
    age: f32,
    strength: f32,
}

/// The shock of a click: a disc that shoves the rain aside as it opens.
struct Blast {
    at: (f32, f32),
    age: f32,
}

pub struct Rain {
    streams: Vec<Stream>,
    ripples: Vec<Ripple>,
    blast: Option<Blast>,
    grid: (i32, i32),
    rng: Rng,
    surge: f32,
    tide: f32,
}

/// Trails fade through four shades and then into lighter glyphs. Sharing so few
/// colours is what lets neighbouring streams be drawn together.
const SHADES: [f32; 4] = [0.22, 0.46, 0.74, 1.0];

fn fade(lane: usize, light: f32) -> Ink {
    let step = SHADES.iter().position(|&shade| light <= shade + 0.05);
    shade(lane, SHADES[step.unwrap_or(SHADES.len() - 1)])
}

impl Rain {
    pub fn new(seed: u32) -> Self {
        Self {
            streams: Vec::new(),
            ripples: Vec::new(),
            blast: None,
            grid: (0, 0),
            rng: Rng::new(seed),
            surge: 0.0,
            tide: 0.0,
        }
    }

    fn prepare(&mut self, w: i32, h: i32) {
        self.streams.clear();
        self.ripples.clear();
        self.grid = (w, h);
        let mut x = self.rng.unit() * 2.0;
        while x < w as f32 {
            // Heavier curtains drift in and out across the screen.
            let curtain = ((x / w as f32 * 19.0).sin() * 0.5 + 0.5).powi(2);
            let layer = match self.rng.unit() {
                v if v < 0.46 => 0,
                v if v < 0.76 => 1,
                _ => 2,
            };
            let speed = 3.0 + layer as f32 * 4.0 + self.rng.unit() * (2.0 + layer as f32 * 2.8);
            let share = 0.26 + self.rng.unit() * 0.30 + layer as f32 * 0.10;
            let length = ((h as f32 * share) as i32).max(4);
            self.streams.push(Stream {
                x: x as i32,
                y: self.rng.unit() * (h + length) as f32 - length as f32 * 0.4,
                speed,
                length,
                layer,
                key: self.rng.next(),
                trail: vec![0.0; h as usize],
                motion: None,
            });
            x += 1.0 + self.rng.unit() * (2.3 - curtain * 1.6);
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
        // The last fifth of the screen is water. Nearer drops land further down.
        let pool = if f.h >= 16 { f.h - f.h / 5 } else { f.h };
        let surface = [pool, pool + (f.h - pool) / 4, pool + (f.h - pool) / 2];

        if let Some((x, y)) = ctx.click {
            self.blast = Some(Blast {
                at: (x as f32 * CELL_WIDTH, y as f32),
                age: 0.0,
            });
        }
        let obstacle = if let Some(blast) = &mut self.blast {
            blast.age += ctx.dt;
            let open = 1.0 - (1.0 - blast.age / 0.55).max(0.0).powi(3);
            Some(Obstacle {
                x: blast.at.0,
                y: blast.at.1,
                radius: 1.0 + open * f.h as f32 * 0.34,
            })
        } else {
            ctx.mouse.map(|(x, y)| Obstacle {
                x: x as f32 * CELL_WIDTH,
                y: y as f32,
                radius: (f.h as f32 * 0.106).clamp(2.65, 5.5),
            })
        };
        let flash = self
            .blast
            .as_ref()
            .map_or(0.0, |blast| (1.0 - blast.age / 0.40).max(0.0));
        if self.blast.as_ref().is_some_and(|blast| blast.age > 0.70) {
            self.blast = None;
        }

        let speed = 0.68 + intensity * 0.85 + bass * 1.65 + self.surge * 0.72;
        let characters: [&[u8]; 3] = [b".:10+234", b"01KX7894<>", b"@M00127HX[{}]"];
        let shimmer = (ctx.time * 2.0) as u32;
        for stream in &mut self.streams {
            let before = stream.y;
            stream.advance(ctx.dt, stream.speed * speed, obstacle);
            let floor = surface[stream.layer];
            let bend = stream.motion.map_or(0.0, |motion| motion.offset);
            if pool < f.h && stream.layer > 0 && before < floor as f32 && stream.y >= floor as f32 {
                self.ripples.push(Ripple {
                    x: stream.x as f32 + bend / CELL_WIDTH,
                    depth: stream.layer as f32 * 0.5,
                    age: 0.0,
                    strength: 0.30 + stream.layer as f32 * 0.20,
                });
            }
            if stream.y as i32 - stream.length > floor {
                stream.y = -self.rng.unit() * (f.h as f32 * 0.41 + 3.0);
                stream.key = self.rng.next();
                stream.trail.fill(0.0);
                stream.motion = None;
            }
            let head = stream.y.floor() as i32;
            let symbols = characters[stream.layer];
            let phase = (self.tide - stream.x as f32 / f.w as f32).rem_euclid(1.0);
            let front = (1.0 - (phase - 0.5).abs() * 5.5).max(0.0);
            let pulse = front * (mids * 0.62 + self.surge * 0.66);
            let length = stream.length + (front * mids * (f.h / 9) as f32) as i32;
            for y in (head - length + 1).max(0)..=head.min(floor - 1) {
                let age = head - y;
                let tail = age as f32 / length as f32;
                let grain = hash(stream.key ^ (y as u32).wrapping_mul(65_537));
                if tail > 0.80 && grain.is_multiple_of(3) {
                    continue;
                }
                let leading = age == 0;
                let bend = if leading {
                    bend / CELL_WIDTH
                } else {
                    stream.trail[y as usize]
                };
                let gleam = (bend.abs() * 0.12).min(0.72) * (1.0 - tail * 0.65);
                let change = treble > 0.23 && pulse > 0.25 && grain % 11 == shimmer % 11;
                let key = if change { hash(grain ^ shimmer) } else { grain };
                let glyph = if stream.layer == 0 && tail > 0.45 || tail > 0.72 {
                    '·'
                } else {
                    symbols[key as usize % symbols.len()] as char
                };
                let level = if leading {
                    [0.42, 0.74, 1.0][stream.layer]
                } else {
                    (0.10 + (1.0 - tail).powf(1.6) * 0.66) * (0.56 + stream.layer as f32 * 0.22)
                };
                // The musical crest stays near each head.
                let crest = (1.0 - age as f32 / (3.0 + stream.layer as f32 * 1.6)).max(0.0);
                let accent = if gleam > 0.49 || leading && stream.layer == 2 {
                    4
                } else if pulse > 0.48 && crest > 0.12 {
                    2
                } else {
                    0
                };
                let light = level + pulse * crest * 0.70 + gleam * 0.60 + flash * 0.5;
                f.put(
                    stream.x + bend.round() as i32,
                    y,
                    glyph,
                    fade(accent, light),
                );
            }
            // What is about to land already shows in the water.
            if pool < f.h && stream.layer > 0 && head >= floor - 7 {
                let near = (1.0 - (head - floor) as f32 / length as f32).clamp(0.0, 1.0);
                let reach = ((f.h - floor) as f32 * (0.35 + 0.35 * near)) as i32;
                let ink = fade(0, near * 0.24);
                for y in floor + 1..(floor + 1 + reach).min(f.h) {
                    let sway = (ctx.time * 1.7 + y as f32 * 1.3).sin() * 0.9;
                    f.put(stream.x + sway as i32, y, '╎', ink);
                }
            }
        }
        self.ripple(f, ctx.dt, pool);
    }

    fn ripple(&mut self, f: &mut Frame, dt: f32, pool: i32) {
        let depth = (f.h - pool) as f32;
        for ripple in &mut self.ripples {
            ripple.age += dt;
            let open = (ripple.age * 1.9).sqrt();
            let radius = 1.0 + open * (5.0 + ripple.depth * 5.0);
            let y = pool as f32 + depth * (0.10 + ripple.depth * 0.5);
            let light = ripple.strength * (1.0 - ripple.age / 1.5);
            let ink = fade(0, light);
            let steps = (radius * 7.0) as i32;
            for step in 0..steps {
                let (s, c) = (step as f32 * std::f32::consts::TAU / steps as f32).sin_cos();
                let (px, py) = (ripple.x + 0.5 + c * radius, y + s * radius * 0.21);
                if py >= pool as f32 {
                    f.dot((px * 2.0) as i32, (py * 4.0) as i32, ink);
                }
            }
        }
        self.ripples.retain(|ripple| ripple.age < 1.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    #[test]
    fn drops_leave_ripples_and_a_click_parts_the_rain() {
        let config = Config::default();
        let mut rain = Rain::new(47);
        let mut frame = Frame::new(110, 34);
        let mut ripples = 0;
        let mut pushed = 0;
        for tick in 0..240 {
            frame.clear();
            rain.draw(
                &mut frame,
                &SceneFrame {
                    config: &config,
                    audio: Signal::default(),
                    time: tick as f32 / 60.0,
                    dt: 1.0 / 60.0,
                    mouse: None,
                    click: (tick == 120).then_some((55, 14)),
                },
            );
            ripples = ripples.max(rain.ripples.len());
            if tick == 150 {
                pushed = rain.streams.iter().filter(|s| s.motion.is_some()).count();
            }
        }
        assert!(ripples > 3, "{ripples}");
        assert!(pushed > 4, "{pushed}");
    }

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
                ctx.mouse = Some((20 + (tick - 25) * 3, 19));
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
