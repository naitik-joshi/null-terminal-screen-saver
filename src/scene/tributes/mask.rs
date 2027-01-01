//! For MF DOOM. A riveted iron mask in the dark, relit by one moving lamp, and
//! a single orange square.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, blend, ease, hex, noise, polygon, segment, slab, smooth, spline,
        stamp,
    },
    scene::hash,
    terminal::{Cell, Frame},
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x0b0b0c,
        [0xc9ccd1, 0xff7a1f, 0xff9a52, 0x8b8f96, 0xf0f0ee],
        &[
            (0x0b0b0d, 0xf3f5f7),
            (0x1c0c04, 0xff7a1f),
            (0x0b0b0c, 0x26272a),
            (0x080c0a, 0x3d6450),
            (0x0b0b0c, 0x4b4d52),
        ],
    )
}

const SQUARE: Point = (50.0, -14.0);

/// A point on the mask, ready to be lit from anywhere.
#[derive(Clone, Copy)]
struct Facet {
    at: Point,
    normal: [f32; 3],
    /// How much light the metal gives back. Zero is a hole.
    metal: f32,
    /// What it picks up from the room without the lamp.
    room: f32,
}

pub struct Mask {
    picture: Picture,
    view: Option<View>,
    facets: Vec<(i32, i32, [Option<Facet>; 4])>,
    lamp: Point,
    strikes: Vec<(Point, f32)>,
    glow: f32,
}

fn face() -> Vec<Point> {
    let half = [
        (0.0, -34.0),
        (10.0, -33.0),
        (18.5, -28.0),
        (22.8, -18.0),
        (23.2, -6.0),
        (21.8, 6.0),
        (18.8, 16.0),
        (14.0, 25.5),
        (7.5, 32.0),
        (0.0, 34.0),
    ];
    let left = half[1..9].iter().rev().map(|&(x, y)| (-x, y));
    spline(&half.iter().copied().chain(left).collect::<Vec<_>>(), 5)
}

const EYE: [Point; 6] = [
    (4.4, -2.2),
    (8.2, -6.6),
    (16.2, -7.4),
    (19.0, -4.4),
    (14.6, -0.8),
    (7.4, -0.2),
];
const RIVETS: [Point; 7] = [
    (12.5, -27.0),
    (19.6, -16.5),
    (20.0, 3.5),
    (15.6, 18.0),
    (8.4, 28.0),
    (4.6, -29.5),
    (3.6, -17.0),
];

/// Height of the metal above the table it was beaten on.
fn height(p: Point, edge: f32) -> f32 {
    let (x, y) = (p.0.abs(), p.1);
    let bell = |distance: f32, width: f32| (-(distance / width).powi(2)).exp();
    let dome = (1.0 - (x / 26.0).powi(2) * 0.9 - (y / 44.0).powi(2) * 0.8).max(0.0);
    let mut z = 17.0 * dome.sqrt();
    // A heavy brow that drops toward the nose.
    z += 3.4 * bell(segment((x, y), (3.0, -7.0), (20.5, -12.6)), 2.5);
    let bridge = 1.7 + (y + 9.0).max(0.0) * 0.21;
    let nose = (1.0 - x / (bridge * 1.55)).max(0.0);
    z += 7.5 * nose * smooth(-13.0, -4.0, y) * smooth(12.0, 9.0, y);
    z += 2.6 * bell((x - 13.0).hypot((y - 6.5) * 1.2), 6.5);
    z -= 1.7 * smooth(0.9, -0.9, slab((x, y), (0.0, 18.5), (12.0, 5.0), 1.5));
    // Seams between the plates.
    let seam = |d: f32| bell(d, 0.55);
    if y < -10.0 {
        z -= 1.5 * seam(x);
    }
    z -= 1.3 * seam(segment((x, y), (18.0, -2.0), (24.0, 1.0)));
    z -= 1.2 * seam(segment((x, y), (12.0, 12.5), (22.0, 9.0)));
    for rivet in RIVETS {
        let d = (x - rivet.0).hypot(y - rivet.1);
        z += 1.5 * (1.0 - (d / 1.5).powi(2)).max(0.0).sqrt();
    }
    z - 4.0 * smooth(-2.2, 0.0, edge)
}

fn room(p: Point) -> Rgb {
    let mut color = blend(hex(0x0b0b0c), hex(0x26272a), smooth(-30.0, 26.0, p.1));
    // Rooftops across the street, with their water tanks.
    let block = (p.0 / 13.0).floor();
    let key = hash(block as i32 as u32 ^ 0x2d);
    let (within, tall) = (p.0 - block * 13.0, 8.0 + (key % 17) as f32);
    let top = 31.0 - tall;
    let tank = (within - 6.5).abs();
    let crown = match key >> 6 & 3 {
        0 if tank < 2.4 => 7.4 - tank * 0.7,
        0 if (tank - 2.0).abs() < 0.4 => 3.0,
        1 if tank < 0.35 => 9.0,
        2 if within < 5.0 => 2.6,
        _ => 0.0,
    };
    if p.1 > top - crown {
        color = hex(0x0b0b0c);
        let (wx, wy) = (within.rem_euclid(3.2), (p.1 - top).rem_euclid(4.4));
        let room = hash(key ^ (within / 3.2) as u32 ^ (((p.1 - top) / 4.4) as u32) << 6);
        if p.1 > top + 2.0 && wx > 1.0 && wx < 2.3 && wy > 1.0 && wy < 3.0 && room % 7 == 0 {
            color = hex(0x4b4d52);
        }
    }
    // A hood and cape around the mask, in one dark green with long folds.
    let x = p.0.abs();
    let cowl = [
        (0.0, -39.5),
        (12.0, -38.6),
        (22.0, -33.0),
        (28.6, -20.0),
        (30.0, -4.0),
        (28.0, 9.0),
        (29.5, 19.0),
        (44.0, 26.0),
        (58.0, 36.0),
        (64.0, 60.0),
        (0.0, 60.0),
    ];
    let cloth = polygon((x, p.1), &cowl);
    if cloth < 0.0 {
        // Light comes from the left, so each fold has one bright side.
        let side = if p.0 < 0.0 { 1.0 } else { 0.62 };
        let folds = [
            ((26.0, 12.0), (41.0, 48.0), 1.5),
            ((20.5, 24.0), (26.0, 48.0), 1.2),
            ((12.0, 33.0), (13.0, 48.0), 1.0),
            ((33.0, 23.0), (54.0, 48.0), 1.3),
        ];
        let mut light: f32 = 0.20 + smooth(-26.0, 10.0, -p.1) * 0.10;
        for (a, b, width) in folds {
            let fold = segment((x, p.1), a, b);
            if fold < width {
                light = 0.50;
            } else if fold < width * 2.4 && x < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                light = 0.06;
            }
        }
        // The lip of the hood, and the dark inside it.
        if cloth > -2.0 && p.1 < 20.0 {
            light = 0.78;
        } else if x < 26.0 && p.1 < 24.0 && cloth < -3.6 {
            light = 0.03;
        }
        color = blend(
            hex(0x080c0a),
            hex(0x3d6450),
            (light * side * 12.0).round() / 12.0,
        );
    }
    color
}

impl Mask {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            picture: Picture::new(scheme),
            view: None,
            facets: Vec::new(),
            lamp: (-22.0, -24.0),
            strikes: Vec::new(),
            glow: 0.0,
        }
    }

    fn forge(&mut self, view: &View) {
        self.view = Some(*view);
        self.facets.clear();
        let outline = face();
        for y in 0..view.h {
            for x in 0..view.w {
                let middle = view.cell((x, y));
                if middle.0.abs() > 26.0 {
                    continue;
                }
                let facet = |i: i32| {
                    let fx = x as f32 + 0.25 + (i % 2) as f32 * 0.5;
                    let fy = y as f32 * 2.0 + 0.5 + (i / 2) as f32;
                    let p = view.local(fx, fy);
                    let edge = polygon(p, &outline);
                    if edge > 0.0 {
                        return None;
                    }
                    let ax = (p.0.abs(), p.1);
                    let eye = polygon(ax, &EYE);
                    let slit = ((ax.0 / 3.5).round() * 3.5 - ax.0).abs() - 0.78;
                    let mouth = slab(ax, (0.0, 18.5), (11.0, 3.6), 0.8).max(slit);
                    let hole = eye.min(mouth);
                    let z = |dx: f32, dy: f32| {
                        let q = (p.0 + dx, p.1 + dy);
                        height(q, polygon(q, &outline))
                    };
                    let (dx, dy) = (z(-0.5, 0.0) - z(0.5, 0.0), z(0.0, -0.5) - z(0.0, 0.5));
                    let length = (dx * dx + dy * dy + 1.0).sqrt();
                    let normal = [dx / length, dy / length, 1.0 / length];
                    // Brushed along its width and worn in patches.
                    let grain = noise(p.0 * 0.22, p.1 * 1.3) * 0.16;
                    let wear = smooth(0.66, 0.80, noise(p.0 * 0.16 + 9.0, p.1 * 0.16)) * 0.22;
                    let rim = smooth(0.0, 1.3, hole);
                    Some(Facet {
                        at: p,
                        normal,
                        metal: if hole < 0.0 {
                            0.0
                        } else {
                            (0.95 - grain - wear) * (0.5 + rim * 0.5)
                        },
                        room: (0.07 + 0.09 * (-normal[1]).max(0.0)) * smooth(0.0, -3.0, edge),
                    })
                };
                let four = std::array::from_fn(|i| facet(i as i32));
                if four.iter().any(Option::is_some) {
                    self.facets.push((x, y, four));
                }
            }
        }
    }
}

impl Piece for Mask {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.picture.show(f, &view, room);
        if self.view != Some(view) {
            self.forge(&view);
        }
        // The lamp wanders by itself and comes when called.
        let t = ctx.time;
        let idle = ((t * 0.43).sin() * 34.0, -12.0 + (t * 0.31).cos() * 24.0);
        let target = ctx.mouse.map_or(idle, |at| view.cell(at));
        let rate = if ctx.mouse.is_some() { 9.0 } else { 1.4 };
        self.lamp.0 = ease(self.lamp.0, target.0, rate, ctx.dt);
        self.lamp.1 = ease(self.lamp.1, target.1, rate, ctx.dt);
        self.glow = ease(
            self.glow,
            ctx.audio.beat,
            if ctx.audio.beat > self.glow {
                30.0
            } else {
                5.0
            },
            ctx.dt,
        );
        if let Some(at) = ctx.click {
            self.strikes.truncate(3);
            self.strikes.push((view.cell(at), 0.0));
        }
        for strike in &mut self.strikes {
            strike.1 += ctx.dt;
        }
        self.strikes.retain(|strike| strike.1 < 1.1);

        let (lamp, power) = (self.lamp, 1.05 + self.glow * 0.5 + ctx.audio.bass * 0.2);
        let light = |facet: &Option<Facet>| -> f32 {
            let Some(facet) = facet else { return -1.0 };
            if facet.metal == 0.0 {
                return 0.0;
            }
            let [nx, ny, nz] = facet.normal;
            let (dx, dy, dz) = (lamp.0 - facet.at.0, lamp.1 - facet.at.1, 24.0);
            let away = (dx * dx + dy * dy + dz * dz).sqrt();
            let (lx, ly, lz) = (dx / away, dy / away, dz / away);
            let facing = (nx * lx + ny * ly + nz * lz).max(0.0);
            // Halfway between the lamp and the eye straight in front.
            let half = (lx * lx + ly * ly + (lz + 1.0) * (lz + 1.0)).sqrt();
            let gloss = ((nx * lx + ny * ly + nz * (lz + 1.0)) / half).max(0.0);
            let gloss = gloss.powi(24);
            let fall = 1.0 / (1.0 + (away / 58.0).powi(2));
            let ring: f32 = self
                .strikes
                .iter()
                .map(|((sx, sy), age)| {
                    let d = (facet.at.0 - sx).hypot(facet.at.1 - sy) - age * 62.0;
                    (-(d / 3.2).powi(2)).exp() * (1.1 - age) * 0.7
                })
                .sum();
            facet.room
                + facet.metal
                    * ((facing * 0.62 + gloss * 0.85) * fall * power + ring * (0.3 + facing))
        };
        let steps = |light: f32| (light.min(1.0) * 12.0).round() / 12.0;
        for (x, y, four) in &self.facets {
            let mut lights = four.each_ref().map(light);
            let outside = lights.iter().filter(|light| **light < 0.0).count();
            if outside >= 2 {
                continue;
            }
            for light in &mut lights {
                *light = steps(light.max(0.0));
            }
            f.mosaic(*x, *y, lights, |light| tone(0, light));
        }

        // Somebody is in there, and watches the lamp.
        if (t / 5.1).fract() > 0.04 {
            let look = (
                (lamp.0 / 40.0).clamp(-1.0, 1.0) * 2.2,
                (lamp.1 / 40.0).clamp(-1.0, 1.0) * 1.0,
            );
            for side in [-1.0, 1.0] {
                let at = (side * 11.6 + look.0, -3.8 + look.1);
                let eye = |p: Point| ((p.0 - at.0) / 1.25).hypot((p.1 - at.1) / 0.9) * 0.9 - 0.9;
                let area = (at.0 - 3.0, at.1 - 2.0, at.0 + 3.0, at.1 + 2.0);
                stamp(f, &view, area, eye, |_| tone(0, 0.58 + self.glow * 0.3));
            }
        }

        // The square. It is the only colour here, and it keeps the beat.
        // Whole cells keep its corners sharp.
        let breath = 0.80 + (t * 1.4).sin() * 0.06 + self.glow * 0.2;
        let ink = tone(1, (breath * 16.0).round() / 16.0);
        let rows = (4.6 * view.unit).round().max(2.0) as i32 + i32::from(self.glow > 0.55);
        let (x, y) = (view.col(SQUARE.0) as i32, view.row(SQUARE.1) as i32);
        for row in y - rows / 2..y - rows / 2 + rows {
            for col in x - rows..x + rows {
                f.set(col, row, Cell::solid(ink));
            }
        }
        // Sparks fall from each blow.
        for (index, ((sx, sy), age)) in self.strikes.iter().enumerate() {
            for i in 0..26 {
                let key = hash(i * 31 + index as u32 * 977 + (sx * 8.0) as u32);
                let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
                let (angle, speed) = (unit(0) * std::f32::consts::TAU, 14.0 + unit(8) * 44.0);
                let life = 0.45 + unit(16) * 0.6;
                if *age > life {
                    continue;
                }
                let x = sx + angle.cos() * speed * age;
                let y = sy + angle.sin() * speed * age * 0.8 + 46.0 * age * age;
                let ink = tone(1, 1.0 - age / life * 0.7);
                if ink != INK {
                    f.speck((view.col(x) * 2.0) as i32, (view.row(y) * 2.0) as i32, ink);
                }
            }
        }
    }
}
