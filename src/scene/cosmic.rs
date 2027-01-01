use std::f32::consts::TAU;

use super::{Rng, SceneFrame, hash};
use crate::{
    canvas::{noise, smooth},
    terminal::Frame,
    theme::{INK, Ink, shade, tone},
};

const ASPECT: f32 = 1.94;
const POINTS: usize = 256;

type Point = (f32, f32);

#[derive(Clone, Copy)]
enum Surface {
    Bands,
    Continents,
    Dust,
}

struct Planet {
    orbit: f32,
    phase: f32,
    size: f32,
    /// First of the two scene tones it is painted with.
    lane: usize,
    surface: Surface,
    moon: bool,
    rings: bool,
}

const fn planet(orbit: f32, phase: f32, size: f32, lane: usize, surface: Surface) -> Planet {
    Planet {
        orbit,
        phase,
        size,
        lane,
        surface,
        moon: false,
        rings: false,
    }
}

/// Every star in a row shares one tone, so a whole sky costs a run per row.
/// Rows differ, and nearer stars are larger, which is enough to add depth.
pub(super) fn star_tone(row: i32) -> Ink {
    let key = hash(row as u32 ^ 0x51);
    shade(
        if key.is_multiple_of(3) { 4 } else { 3 },
        0.22 + (key % 7) as f32 * 0.055,
    )
}

/// Paths and rocks share two tones, one for each half of the plane.
const FAR: f32 = 0.26;
const NEAR: f32 = 0.46;

const PLANETS: [Planet; 6] = [
    planet(0.25, 0.80, 1.05, 8, Surface::Dust),
    planet(0.37, 3.93, 1.75, 4, Surface::Dust),
    Planet {
        moon: true,
        ..planet(0.51, 6.0, 2.35, 2, Surface::Continents)
    },
    planet(0.62, 2.59, 1.5, 4, Surface::Continents),
    Planet {
        rings: true,
        ..planet(0.80, 0.43, 3.5, 8, Surface::Bands)
    },
    Planet {
        moon: true,
        ..planet(0.95, 3.30, 2.7, 6, Surface::Bands)
    },
];

struct Comet {
    /// Distance from the sun, in rows on both axes.
    at: Point,
    velocity: Point,
    age: f32,
}

struct SkyPoint {
    x: f32,
    y: f32,
    light: f32,
}

pub struct Cosmos {
    circle: [Point; POINTS],
    sky: [SkyPoint; 896],
    belt: [(Point, f32); 420],
    camera: Point,
    orbit_time: f32,
    comets: Vec<Comet>,
    hole: super::singularity::Singularity,
    galaxy: super::galaxy::Galaxy,
}

#[derive(Clone, Copy)]
struct View {
    center: Point,
    size: f32,
    tilt: f32,
    slant: f32,
}

impl View {
    fn project(self, x: f32, z: f32) -> Point {
        let x = x * self.size;
        (
            self.center.0 + x,
            self.center.1 + z * self.size * self.tilt + x * self.slant,
        )
    }
}

impl Cosmos {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            circle: std::array::from_fn(|i| {
                let (s, c) = (i as f32 * TAU / POINTS as f32).sin_cos();
                (c, s)
            }),
            sky: std::array::from_fn(|i| {
                let (x, mut y) = (rng.unit(), rng.unit());
                // Two stars in five gather along a faint river across the sky.
                if i % 5 < 2 {
                    let along = 0.86 - x * 0.72 + (x * 5.0).sin() * 0.05;
                    y = (along + (y - 0.5) * 0.30).rem_euclid(1.0);
                }
                SkyPoint {
                    x,
                    y,
                    light: rng.unit(),
                }
            }),
            belt: std::array::from_fn(|_| {
                let (s, c) = (rng.unit() * TAU).sin_cos();
                let radius = 0.67 + (rng.unit() + rng.unit() - 1.0) * 0.06;
                ((c * radius, s * radius), rng.unit())
            }),
            camera: (0.0, 0.0),
            orbit_time: 0.0,
            comets: Vec::new(),
            hole: Default::default(),
            galaxy: Default::default(),
        }
    }

    fn background(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let target = ctx.mouse.map_or((0.0, 0.0), |(x, y)| {
            (x as f32 / f.w as f32 - 0.5, y as f32 / f.h as f32 - 0.5)
        });
        let follow = (ctx.dt * 2.6).min(1.0);
        self.camera.0 += (target.0 - self.camera.0) * follow;
        self.camera.1 += (target.1 - self.camera.1) * follow;
        let count = ((f.w * f.h) / 18).max(8) as usize;
        for (i, star) in self.sky.iter().take(count).enumerate() {
            let depth = star.light.powi(3);
            let x = (star.x * f.w as f32 - self.camera.0 * (0.8 + depth * 7.0)) as i32;
            let y = (star.y * f.h as f32 - self.camera.1 * (0.5 + depth * 3.0)) as i32;
            let glyph = if !ctx.config.ascii && i % 7 == 0 && star.light > 0.73 {
                '•'
            } else if ctx.config.ascii {
                '.'
            } else {
                '·'
            };
            f.put(x, y, glyph, star_tone(y));
        }
    }

    pub fn orbit(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.background(f, ctx);
        self.orbit_time += ctx.dt * (0.67 + ctx.audio.bass * 0.27);
        let view = View {
            center: (
                f.w as f32 * 0.50 + self.camera.0 * 3.4,
                f.h as f32 * 0.49 + self.camera.1,
            ),
            size: (f.w as f32 * 0.49).min(f.h as f32 * 2.10),
            tilt: 0.214 + self.camera.1 * 0.19,
            slant: -0.086 + self.camera.0 * 0.14,
        };
        let unit = (f.h as f32 / 34.0).clamp(0.55, 2.4);
        let mut bodies = [(0.0, 0.0, 0.0); 6];
        for (planet, body) in PLANETS.iter().zip(&mut bodies) {
            // The far side of every path is fainter, which gives the plane depth.
            for (j, &(a, b)) in self.circle.iter().enumerate() {
                let next = self.circle[(j + 1) % POINTS];
                let (p, q) = (
                    view.project(a * planet.orbit, b * planet.orbit),
                    view.project(next.0 * planet.orbit, next.1 * planet.orbit),
                );
                let ink = shade(3, if b < 0.0 { FAR } else { NEAR });
                for t in [0.0, 0.5] {
                    let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                    f.dot((x * 2.0) as i32, (y * 4.0) as i32, ink);
                }
            }
            let angle = planet.phase + self.orbit_time * (0.50 / (planet.orbit + 0.32));
            let (z, x) = angle.sin_cos();
            let p = view.project(x * planet.orbit, z * planet.orbit);
            *body = (p.0, p.1, z);
        }
        // Each rock crosses a dot every third of a second or so. Moving them in
        // fine steps together looks the same and leaves most frames alone.
        let (bs, bc) = ((self.orbit_time * 12.0).floor() / 12.0 * 0.13).sin_cos();
        for &((x, z), grain) in &self.belt {
            let depth = z * bc + x * bs;
            let p = view.project(x * bc - z * bs, depth);
            let y = p.1 + (grain - 0.5) * unit * 1.5;
            let light = if depth < 0.0 { FAR } else { NEAR };
            f.dot((p.0 * 2.0) as i32, (y * 4.0) as i32, shade(3, light));
        }
        self.fly(f, ctx, view.center, unit);

        let mut order = [0, 1, 2, 3, 4, 5];
        order.sort_unstable_by(|&i, &j| bodies[i].2.total_cmp(&bodies[j].2));
        let split = order.iter().take_while(|&&i| bodies[i].2 < 0.0).count();
        for &i in &order[..split] {
            self.planet(f, ctx, &PLANETS[i], bodies[i], view.center, unit);
        }
        self.sun(f, ctx, view.center, unit);
        for &i in &order[split..] {
            self.planet(f, ctx, &PLANETS[i], bodies[i], view.center, unit);
        }
    }

    fn sun(&self, f: &mut Frame, ctx: &SceneFrame<'_>, center: Point, unit: f32) {
        let beat = ctx.audio.beat;
        let radius = (unit * (3.5 + beat * 0.5)).min(f.h as f32 * 0.16);
        let reach = radius * (2.15 + ctx.audio.energy * 0.3);
        let light = |x: f32, y: f32| {
            let (dx, dy) = ((x - center.0) / ASPECT, y - center.1);
            let distance = dx.hypot(dy);
            if distance < radius {
                let nz = (1.0 - (distance / radius).powi(2)).sqrt();
                // Slow convection, and a limb that darkens toward the edge.
                let boil = noise(
                    dx * 0.9 + ctx.time * 0.10,
                    dy * 1.1 - ctx.time * 0.07 + nz * 1.5,
                );
                return 2.0 + nz * nz * 0.94 + (boil - 0.5) * 0.30 + beat * 0.15;
            }
            let fade = 1.0 - (distance - radius) / (reach - radius);
            if fade <= 0.0 {
                return 0.0;
            }
            (fade * fade * (0.52 + beat * 0.3) * 9.0).round() / 9.0
        };
        let across = (reach * ASPECT).ceil() as i32;
        for y in (center.1 - reach) as i32..=(center.1 + reach).ceil() as i32 {
            for x in center.0 as i32 - across..=center.0 as i32 + across {
                let (fx, fy) = (x as f32, y as f32);
                let four = [
                    light(fx + 0.25, fy + 0.25),
                    light(fx + 0.75, fy + 0.25),
                    light(fx + 0.25, fy + 0.75),
                    light(fx + 0.75, fy + 0.75),
                ];
                if four.iter().all(|light| *light < 0.02) {
                    continue;
                }
                f.mosaic(x, y, four, |light| {
                    if light >= 1.5 {
                        tone(1, light - 2.0)
                    } else {
                        tone(0, light)
                    }
                });
            }
        }
    }

    fn planet(
        &self,
        f: &mut Frame,
        ctx: &SceneFrame<'_>,
        planet: &Planet,
        (px, py, depth): (f32, f32, f32),
        sun: Point,
        unit: f32,
    ) {
        let radius = planet.size * unit * (1.0 + 0.24 * depth);
        let (dx, dy) = ((sun.0 - px) / ASPECT, sun.1 - py);
        let away = dx.hypot(dy).max(0.5);
        // Light comes from the sun, partly from behind when a planet is nearer.
        let (lx, ly, lz) = (dx / away * 0.84, dy / away * 0.84, 0.34 - depth * 0.22);
        let spin = ctx.time * 0.16 + planet.phase;
        let moon_angle = self.orbit_time * 2.2 + planet.phase;
        let (ms, mc) = moon_angle.sin_cos();
        let moon = (
            px + mc * (radius + 1.4 * unit) * ASPECT,
            py + ms * (radius * 0.42 + 0.3 * unit),
        );
        let draw_moon = |f: &mut Frame| {
            if planet.moon {
                f.put(moon.0 as i32, moon.1 as i32, '•', tone(10, 0.72));
            }
        };
        if ms < 0.0 {
            draw_moon(f);
        }
        let rings = |f: &mut Frame, near: bool| {
            if !planet.rings {
                return;
            }
            // A bright inner band, a dark gap, and a thin outer edge.
            for (r, light) in [(1.45, 0.62), (1.72, 0.90), (2.10, 0.50)] {
                let steps = (radius * r * 22.0) as i32;
                for step in 0..steps {
                    let angle = step as f32 * std::f32::consts::PI / steps as f32;
                    let (s, c) = angle.sin_cos();
                    let (x, y) = (
                        c * r * radius,
                        if near { s } else { -s } * r * radius * 0.25,
                    );
                    let (x, y) = (px + x * ASPECT, py + y - x * 0.20);
                    // The planet throws its shadow across the far side.
                    let hidden = !near && c * -lx > 0.1 && c.abs() < 0.62;
                    if !hidden {
                        f.speck((x * 2.0) as i32, (y * 2.0) as i32, tone(10, light));
                    }
                }
            }
        };
        rings(f, false);
        let sample = |x: f32, y: f32| -> (usize, f32) {
            let (nx, ny) = ((x - px) / (radius * ASPECT), (y - py) / radius);
            let squared = nx * nx + ny * ny;
            if squared >= 1.0 {
                return (0, -1.0);
            }
            let nz = (1.0 - squared).sqrt();
            let lit = nx * lx + ny * ly + nz * lz;
            let day = smooth(-0.10, 0.62, lit);
            let lon = nx.atan2(nz) + spin;
            let (second, relief) = match planet.surface {
                Surface::Bands => {
                    let jet = (ny * 9.0 + (lon * 2.0).sin() * 0.35).sin();
                    (jet > 0.25, jet * 0.10)
                }
                Surface::Continents => {
                    let land = noise(lon * 1.9 + 40.0, ny * 2.6 + planet.phase);
                    (land > 0.56, 0.0)
                }
                Surface::Dust => {
                    let haze = noise(lon * 2.4, ny * 4.0 + planet.phase);
                    (haze > 0.66, (haze - 0.5) * 0.22)
                }
            };
            let rim = (1.0 - nz).powi(3) * day * 0.28;
            let light = 0.09 + day * (0.80 + relief) + rim + ctx.audio.mids * 0.10 * day;
            (planet.lane + usize::from(second), light)
        };
        for y in (py - radius).floor() as i32..=(py + radius).ceil() as i32 {
            for x in (px - radius * ASPECT).floor() as i32..=(px + radius * ASPECT).ceil() as i32 {
                let (fx, fy) = (x as f32, y as f32);
                let four = [
                    sample(fx + 0.25, fy + 0.25),
                    sample(fx + 0.75, fy + 0.25),
                    sample(fx + 0.25, fy + 0.75),
                    sample(fx + 0.75, fy + 0.75),
                ];
                // One pigment for the cell, whichever covers most of it.
                let Some(&(lane, _)) = four
                    .iter()
                    .filter(|(_, light)| *light >= 0.0)
                    .max_by_key(|(lane, _)| four.iter().filter(|other| other.0 == *lane).count())
                else {
                    continue;
                };
                f.mosaic(x, y, four.map(|(_, light)| light.max(0.0)), |light| {
                    if light < 0.02 {
                        INK
                    } else {
                        tone(lane, (light * 12.0).round() / 12.0)
                    }
                });
            }
        }
        rings(f, true);
        if ms >= 0.0 {
            draw_moon(f);
        }
    }

    /// Comets fall in from wherever somebody clicked and whip round the sun.
    fn fly(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, sun: Point, unit: f32) {
        if let Some((x, y)) = ctx.click {
            let at = ((x as f32 - sun.0) / ASPECT, y as f32 - sun.1);
            let away = at.0.hypot(at.1).max(1.0);
            let speed = 15.0 * unit.sqrt();
            self.comets.truncate(3);
            self.comets.push(Comet {
                at,
                velocity: (
                    -at.1 / away * speed - at.0 / away * 4.0,
                    at.0 / away * speed * 0.5,
                ),
                age: 0.0,
            });
        }
        for comet in &mut self.comets {
            comet.age += ctx.dt;
            let (x, y) = comet.at;
            let away = x.hypot(y).max(3.0 * unit);
            let pull = 2600.0 * unit / (away * away * away);
            comet.velocity.0 -= x * pull * ctx.dt;
            comet.velocity.1 -= y * pull * ctx.dt;
            comet.at.0 += comet.velocity.0 * ctx.dt;
            comet.at.1 += comet.velocity.1 * ctx.dt;
            // Sunlight blows the tail straight outward, longest close in.
            let length = (190.0 * unit / away).clamp(6.0, 30.0);
            let fade = (comet.age * 3.0).min(1.0) * (1.0 - comet.age / 9.0).max(0.0);
            for step in (0..(length * 3.0) as i32).rev() {
                let t = step as f32 / (length * 3.0);
                let spread = (hash(step as u32 * 7) % 100) as f32 / 100.0 - 0.5;
                let (px, py) = (
                    comet.at.0 + x / away * t * length - y / away * spread * t * 3.4,
                    comet.at.1 + y / away * t * length + x / away * spread * t * 3.4,
                );
                f.dot(
                    ((sun.0 + px * ASPECT) * 2.0) as i32,
                    ((sun.1 + py) * 4.0) as i32,
                    tone(7, ((1.0 - t) * fade * 5.0).ceil() / 5.0),
                );
            }
            f.speck(
                ((sun.0 + comet.at.0 * ASPECT) * 2.0) as i32,
                ((sun.1 + comet.at.1) * 2.0) as i32,
                tone(10, fade),
            );
        }
        self.comets.retain(|comet| comet.age < 9.0);
    }

    pub fn galaxy(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.background(f, ctx);
        self.galaxy.draw(f, ctx, self.camera);
        // A few foreground stars, kept off the disk so they never cut into it.
        for (i, star) in self.sky.iter().take(34).enumerate() {
            let x = (star.x * f.w as f32 - self.camera.0 * 6.0) as i32;
            let y = (star.y * f.h as f32 - self.camera.1 * 3.4) as i32;
            if star.light > 0.44 && !f.lit(x, y) {
                let glyph = if i % 5 == 0 { '•' } else { '·' };
                f.put(x, y, glyph, star_tone(y));
            }
        }
    }

    pub fn singularity(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        self.hole.draw(
            f,
            ctx,
            self.sky.iter().map(|star| (star.x, star.y, star.light)),
        );
    }
}
