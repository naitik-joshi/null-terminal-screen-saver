//! For every record. The grooves are the last few seconds of sound, lit by a
//! sheen that stays put while the disc turns underneath it.

use std::f32::consts::TAU;

use crate::{
    canvas::{
        Picture, Point, Rgb, View, blend, disc, ease, hex, noise, quarters, segment, slab, smooth,
        stamp, turn,
    },
    scene::hash,
    terminal::Frame,
    theme::{INK, Ink, Scheme, tone},
};

use super::{Piece, SceneFrame};

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x0c0807,
        [0xffb067, 0x6ad0c6, 0xff7a3c, 0xd98bb5, 0xffeed6],
        &[
            (0x0a0a0d, 0xe4e9f5),
            (0x0a0a0d, 0x62cfc8),
            (0x0a0a0d, 0xe57ab2),
            (0x2b1a10, 0xffe8c6),
            (0x2b0f07, 0xff7433),
            (0x0c0807, 0x7a482a),
            (0x1a1b20, 0xf6f8fc),
            (0x1a0505, 0xff4a36),
            (0x0a1a10, 0x6fe08a),
        ],
    )
}

const CENTER: Point = (-16.0, 0.0);
const RADIUS: f32 = 35.5;
const LABEL: f32 = 12.5;
const PIVOT: Point = (45.0, -25.0);
const ARM: f32 = 58.0;
const SLIDER: f32 = 58.0;
const METER: f32 = 49.5;
const RINGS: usize = 19;
/// 33⅓ turns a minute.
const SPEED: f32 = 3.49;

/// What one quarter of a cell on the disc needs to be lit.
#[derive(Clone, Copy)]
struct Spot {
    ring: u8,
    lane: u8,
    sheen: f32,
    at: Point,
}

const OFF: u8 = 255;
const INNER: u8 = 254;

pub struct Vinyl {
    picture: Picture,
    view: Option<View>,
    spots: Vec<(i32, i32, [Spot; 4])>,
    rings: [f32; RINGS],
    elapsed: f32,
    angle: f32,
    spin: f32,
    last: Option<Point>,
    needle: f32,
    wanted: f32,
    lift: f32,
    splash: Option<(f32, f32)>,
    /// How far the dots on the rim have crept from where the strobe holds them.
    creep: f32,
    level: f32,
    warp: f32,
}

fn deck(p: Point, view: &View) -> Rgb {
    let wood = blend(hex(0x24150d), hex(0x120a07), smooth(-38.0, 38.0, p.1));
    // Long grain, and a few knots it has to run around.
    let knot = noise(p.0 * 0.035 + 5.0, p.1 * 0.11) * 9.0;
    let grain = (p.1 * 0.55 + knot + (p.0 * 0.02).sin() * 2.0).sin();
    let wood = blend(wood, hex(0x3d2416), smooth(0.35, 0.95, grain) * 0.34);
    let body = slab(p, (0.0, 0.0), (66.0, 38.6), 3.0);
    let mut color = if body < 0.0 { wood } else { hex(0x0c0807) };
    if body < 0.0 && body > -0.8 && p.1 < 0.0 {
        color = hex(0x5a3520);
    }
    let platter = disc(p, CENTER, RADIUS + 2.6);
    if platter < 1.0 {
        color = hex(0x0d0807);
    }
    if platter < 0.0 {
        color = hex(if platter > -0.7 { 0x6d7078 } else { 0x1b1c21 });
    }
    // A slider for the pitch and a slot for the meter beside it.
    for (x, wide) in [(SLIDER, 1.1), (METER, 2.3)] {
        let slot = slab(p, (x, 4.0), (wide, 14.0), 0.8);
        if slot < 1.0 {
            color = hex(0x3a2214);
        }
        if slot < 0.0 {
            color = hex(0x0c0807);
        }
    }
    if (p.0 - SLIDER - 4.2).abs() < 1.1
        && ((p.1 - 4.0) / 3.5).rem_euclid(1.0) < 0.20
        && (p.1 - 4.3).abs() < 14.4
    {
        color = hex(0x7a482a);
    }
    // Two keys for the speed, and the lamp that shows the motor is on.
    for x in [-59.5, -53.5] {
        let key = slab(p, (x, 32.6), (2.2, 1.9), 0.6);
        if key < 0.8 {
            color = hex(0x0c0807);
        }
        if key < 0.0 {
            color = hex(if p.1 < 32.0 { 0x6d7078 } else { 0x3c3e45 });
        }
    }
    // A shelf of other records, seen from their spines. Each is a whole number
    // of columns wide, so the gaps between them stay clean.
    if (-98.0..-70.0).contains(&p.0) && p.1 > -31.0 && p.1 < 31.5 {
        let key = hash((view.col(p.0) / 3.0).floor() as i32 as u32 ^ 0x51);
        let top = -26.0 + (key % 5) as f32;
        if p.1 > 29.0 {
            color = hex(0x3a2214);
        } else if p.1 > top {
            let title = p.1 - top - 6.0 - (key >> 6 & 7) as f32;
            let sleeves = [
                0x3d1a10, 0x1c3836, 0x4a2c18, 0x3b2030, 0x2a2b31, 0x5a3520, 0x24150d,
            ];
            let sleeve = hex(sleeves[(key >> 8) as usize % sleeves.len()]);
            color = if title.abs() < 1.0 + (key >> 4 & 3) as f32 {
                blend(sleeve, hex(0xffe8c6), 0.42)
            } else {
                sleeve
            };
        }
    }
    color
}

impl Vinyl {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            picture: Picture::new(scheme),
            view: None,
            spots: Vec::new(),
            rings: [0.0; RINGS],
            elapsed: 0.0,
            angle: 0.0,
            spin: SPEED,
            last: None,
            needle: 33.0,
            wanted: 31.0,
            lift: 1.0,
            splash: None,
            creep: 0.0,
            level: 0.0,
            warp: 1.0,
        }
    }

    /// The sheen depends only on where a groove is seen from, so it is worked
    /// out once. Two bright wedges face each other with colour at their edges.
    fn polish(&mut self, view: &View) {
        self.view = Some(*view);
        self.spots.clear();
        for y in 0..view.h {
            for x in 0..view.w {
                let spot = |i: i32| {
                    let fx = x as f32 + 0.25 + (i % 2) as f32 * 0.5;
                    let fy = y as f32 * 2.0 + 0.5 + (i / 2) as f32;
                    let p = view.local(fx, fy);
                    let at = (p.0 - CENTER.0, p.1 - CENTER.1);
                    let r = at.0.hypot(at.1);
                    if r > RADIUS {
                        return Spot {
                            ring: OFF,
                            lane: 0,
                            sheen: 0.0,
                            at,
                        };
                    }
                    if r < LABEL {
                        return Spot {
                            ring: INNER,
                            lane: 0,
                            sheen: 0.0,
                            at,
                        };
                    }
                    let angle = at.1.atan2(at.0);
                    let (main, side) = ((angle + 0.80).cos(), (angle - 0.28).cos().abs());
                    let wedge = main.abs().powi(22);
                    let second = side.powi(70) * 0.55;
                    let lane = if !(0.10..0.34).contains(&wedge) || second > wedge {
                        0
                    } else if (angle + 0.80).tan() > 0.0 {
                        1
                    } else {
                        2
                    };
                    // Bands of silence between the songs, and a raised rim.
                    let gap = [17.6, 24.2, 30.4].iter().any(|g| (r - g).abs() < 0.34);
                    let rim = r > RADIUS - 0.9;
                    let ring = ((r - LABEL) / (RADIUS - LABEL) * RINGS as f32) as u8;
                    Spot {
                        ring: ring.min(RINGS as u8 - 1),
                        lane,
                        sheen: if gap {
                            0.02
                        } else if rim {
                            wedge.max(second) * 0.5 + 0.16
                        } else {
                            wedge.max(second)
                        },
                        at,
                    }
                };
                let four = std::array::from_fn(|i| spot(i as i32));
                if four.iter().any(|spot| spot.ring != OFF) {
                    self.spots.push((x, y, four));
                }
            }
        }
    }

    fn play(&mut self, ctx: &SceneFrame<'_>, view: &View) {
        let pointer = ctx.mouse.map(|at| {
            let p = view.cell(at);
            (p.0 - CENTER.0, p.1 - CENTER.1)
        });
        // A finger on the disc drags it. Letting go hands it back to the motor.
        let mut held = false;
        if let (Some(a), Some(b)) = (self.last, pointer) {
            let r = b.0.hypot(b.1);
            if r < RADIUS && r > 4.0 && a != b {
                let moved = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
                self.spin = ease(self.spin, moved / ctx.dt.max(0.004), 24.0, ctx.dt);
                held = true;
            }
        }
        self.last = pointer;
        if !held {
            self.spin = ease(self.spin, SPEED, 2.6, ctx.dt);
        }
        self.spin = self.spin.clamp(-22.0, 22.0);
        self.angle = (self.angle + self.spin * ctx.dt).rem_euclid(TAU);

        if let Some(at) = ctx.click {
            let p = view.cell(at);
            let r = (p.0 - CENTER.0).hypot(p.1 - CENTER.1);
            if r < RADIUS + 6.0 {
                self.wanted = r.clamp(LABEL + 2.0, RADIUS - 2.0);
                self.lift = 1.0;
            }
        }
        // The arm lifts, swings over and comes down again.
        let travelling = (self.needle - self.wanted).abs() > 0.25;
        if travelling {
            self.needle = ease(self.needle, self.wanted, 4.5, ctx.dt);
        } else if self.lift > 0.0 {
            self.lift = (self.lift - ctx.dt * 3.0).max(0.0);
            if self.lift == 0.0 {
                self.splash = Some((self.needle, 0.0));
            }
        } else {
            self.wanted -= ctx.dt * 0.05;
            self.needle = self.wanted;
            if self.wanted < LABEL + 2.0 {
                self.wanted = RADIUS - 3.0;
                self.lift = 1.0;
            }
        }
        self.splash = self
            .splash
            .map(|(at, age)| (at, age + ctx.dt))
            .filter(|(_, age)| *age < 0.9);

        // New sound is cut at the rim and winds inward as the disc turns.
        self.elapsed += ctx.dt * (self.spin / SPEED).abs();
        while self.elapsed > 0.085 {
            self.elapsed -= 0.085;
            self.rings.rotate_right(1);
            // A disc is never quite flat, so the light rocks as it turns.
            self.warp = 1.0 + 0.10 * self.angle.sin();
            let hush = 0.20 + noise(ctx.time * 2.6, 3.0) * 0.34;
            self.rings[0] = hush + ctx.audio.energy * 0.9 + ctx.audio.beat * 0.5;
        }
    }

    fn arm(&self, f: &mut Frame, view: &View) {
        let (dx, dy) = (CENTER.0 - PIVOT.0, CENTER.1 - PIVOT.1);
        let far = dx.hypot(dy);
        let bend = (far * far + ARM * ARM - self.needle * self.needle) / (2.0 * far * ARM);
        let angle = dy.atan2(dx) - bend.clamp(-1.0, 1.0).acos();
        let rise = self.lift * 1.4;
        // Everything is drawn lying along the x axis and then turned.
        let place = |p: Point| turn((p.0 - PIVOT.0, p.1 - PIVOT.1 + rise), -angle);
        let shape = |p: Point| {
            let p = place(p);
            let tube = segment(p, (0.0, 0.0), (ARM - 5.0, 0.0)) - 0.75;
            let head = slab(p, (ARM - 2.0, 0.0), (3.8, 1.9), 0.7);
            let weight = slab(p, (-7.0, 0.0), (3.4, 2.7), 0.8);
            tube.min(head).min(weight).min(disc(p, (0.0, 0.0), 4.2))
        };
        let box_of = (-32.0, -38.0, 56.0, 38.0);
        let shadow = |p: Point| shape((p.0 + 1.6, p.1 - 2.2 - rise));
        stamp(f, view, box_of, shadow, |_| tone(5, 0.02));
        stamp(f, view, box_of, shape, |p| {
            let (x, y) = place(p);
            let light = if x > ARM - 6.0 {
                0.30
            } else if x < 4.0 {
                0.52
            } else {
                0.86
            };
            tone(
                6,
                if y < 0.0 && x < 4.0 {
                    light + 0.2
                } else {
                    light
                },
            )
        });
    }
}

impl Piece for Vinyl {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.picture.show(f, &view, |p| deck(p, &view));
        if self.view != Some(view) {
            self.polish(&view);
        }
        self.play(ctx, &view);

        let (s, c) = self.angle.sin_cos();
        let warp = self.warp;
        let paint = |spot: &Spot| -> Ink {
            match spot.ring {
                OFF => return INK,
                INNER => {
                    let r = spot.at.0.hypot(spot.at.1);
                    let (x, y) = (spot.at.0 * c + spot.at.1 * s, spot.at.1 * c - spot.at.0 * s);
                    // A low sun with the sea cutting stripes out of it.
                    return if r < 1.0 {
                        tone(6, 0.9)
                    } else if r > LABEL - 0.9 {
                        tone(4, 0.45)
                    } else if (x * x + (y + 0.5) * (y + 0.5)).sqrt() < 7.4
                        && (y < 0.6 || (y * 0.38).fract() > 0.42)
                    {
                        tone(4, 1.0)
                    } else {
                        tone(3, 0.96)
                    };
                }
                _ => {}
            }
            let groove = self.rings[RINGS - 1 - usize::from(spot.ring)].min(1.2);
            let splash = self.splash.map_or(0.0, |(at, age)| {
                let r = LABEL + (f32::from(spot.ring) + 0.5) * (RADIUS - LABEL) / RINGS as f32;
                (1.0 - ((r - at).abs() - age * 26.0).abs() / 2.5).max(0.0) * (0.9 - age) * 0.5
            });
            let light = 0.05 + spot.sheen * warp * (0.24 + groove * 0.62) + splash;
            tone(usize::from(spot.lane), (light.min(1.0) * 8.0).round() / 8.0)
        };
        for (x, y, four) in &self.spots {
            let inks = [&four[0], &four[1], &four[2], &four[3]].map(paint);
            let below = f
                .cell(*x, *y)
                .map_or([INK; 4], |cell| cell.quarters().unwrap_or([cell.base(); 4]));
            f.set(
                *x,
                *y,
                quarters(std::array::from_fn(|i| {
                    if inks[i] == INK { below[i] } else { inks[i] }
                })),
            );
        }
        self.arm(f, &view);
        // Under a strobe the dots on the rim stand still at the right speed, and
        // creep when a hand is on the record.
        self.creep = (self.creep + (self.spin - SPEED) * ctx.dt).rem_euclid(TAU);
        const DOTS: usize = 96;
        for dot in 0..DOTS {
            let angle = dot as f32 / DOTS as f32 * TAU + self.creep;
            let (s, c) = angle.sin_cos();
            let (x, y) = (CENTER.0 + c * (RADIUS + 1.1), CENTER.1 + s * (RADIUS + 1.1));
            let light = 0.46 + 0.34 * (angle + 0.8).cos().abs();
            f.speck(
                (view.col(x) * 2.0) as i32,
                (view.row(y) * 2.0) as i32,
                tone(6, light),
            );
        }
        self.arm(f, &view);
        // The knob rides up and down with the real speed of the disc.
        let knob = 4.0 - (self.spin / SPEED - 1.0).clamp(-1.0, 1.0) * 11.0;
        stamp(
            f,
            &view,
            (SLIDER - 4.0, knob - 3.0, SLIDER + 4.0, knob + 3.0),
            |p| slab(p, (SLIDER, knob), (2.9, 1.5), 0.5),
            |p| tone(6, if p.1 < knob { 0.72 } else { 0.40 }),
        );
        // Lamps climb with the loudness, green to red.
        let heard = (ctx.audio.energy * 1.25 + ctx.audio.beat * 0.25).min(1.0);
        let rate = if heard > self.level { 22.0 } else { 5.0 };
        self.level = ease(self.level, heard, rate, ctx.dt);
        for lamp in 0..10 {
            let y = 16.2 - lamp as f32 * 2.72;
            let on = self.level * 10.0 > lamp as f32 + 0.3;
            let lane = [8, 8, 8, 8, 8, 8, 4, 4, 7, 7][lamp];
            stamp(
                f,
                &view,
                (METER - 3.0, y - 2.0, METER + 3.0, y + 2.0),
                |p| slab(p, (METER, y), (1.7, 0.86), 0.0),
                |_| tone(lane, if on { 1.0 } else { 0.16 }),
            );
        }
        // The strobe beside the platter keeps time with the beat.
        let lamp = 0.45 + ctx.audio.beat * 0.55;
        stamp(
            f,
            &view,
            (-64.0, 22.0, -54.0, 30.0),
            |p| disc(p, (-59.5, 26.0), 1.7),
            |_| tone(7, lamp),
        );
    }
}
