//! For TV Girl. An old set left on in a dark room, showing pink and blue
//! pictures late at night to a cat who has seen them all before.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, blend, disc, ease, hex, noise, polygon, ramp, segment, slab,
        smooth, spline, stamp,
    },
    scene::hash,
    terminal::{Cell, Frame, shape},
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

const PINK: u32 = 0xff9ac1;
const BLUE: u32 = 0x3b49b4;
const NIGHT: u32 = 0x161c5a;
const CREAM: u32 = 0xfff0d8;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x0c0a16,
        [0xff9ac1, 0x8ea2ff, 0xffc79c, 0xb79be8, 0xfff0d8],
        &[
            (0x1c0d1c, PINK),
            (0x0b0d2c, 0x6c86ff),
            (0x1a1520, CREAM),
            (0x2a0a16, 0xf2435f),
            (0x0c0a16, 0x54407c),
            (0xff9ac1, 0xffd9ae),
            (0x0c0a16, 0x7a5f4c),
            (0x6b2350, 0xff7aa9),
            (0x3a2830, 0xb58a70),
        ],
    )
}

const SCREEN: Point = (-9.0, 0.0);
const GLASS: Point = (32.0, 22.5);

pub struct LateShow {
    room: Picture,
    channels: [Picture; 3],
    channel: usize,
    shown: f32,
    snow: f32,
    tear: f32,
    swell: f32,
}

fn glass(p: Point) -> f32 {
    slab(p, SCREEN, GLASS, 7.0)
}

/// What else is in the room, just visible in the light of the picture.
fn furniture(p: Point) -> Option<Rgb> {
    let (x, y) = p;
    let dim = |light: f32| Some(ramp(0x0c0a16, 0x54407c, light));
    // Two prints on the wall: a low sun over water, and a long-stemmed flower.
    let print = (x + 70.0, y + 12.0);
    let frame = slab(print, (0.0, 0.0), (10.0, 13.0), 0.4);
    if frame < 1.2 {
        return if frame > 0.0 {
            dim(0.62)
        } else if disc(print, (0.0, -2.0), 5.6) < 0.0 && print.1 < 1.0 {
            Some(hex(0x8a3c62))
        } else if print.1 > 1.0 && (print.1 * 0.34).fract() > 0.5 {
            Some(hex(0x2b3a86))
        } else {
            dim(if print.1 > 1.0 { 0.22 } else { 0.36 })
        };
    }
    // A shelf with a few paperbacks, a vase, and a plant that is doing fine.
    if slab(p, (70.0, 2.0), (17.0, 0.8), 0.2) < 0.0 {
        return Some(hex(0x5a4038));
    }
    if (53.5..68.0).contains(&x) && y < 1.2 {
        let book = (x / 2.4).floor();
        let key = hash(book as i32 as u32 ^ 0x19);
        if y > -9.0 - (key % 4) as f32 {
            let covers = [0x2b3a86, 0x6b2350, 0x3b2a4a, 0x5a4038, 0x25204a];
            return Some(hex(covers[(key >> 5) as usize % covers.len()]));
        }
    }
    let pot = polygon(p, &[(74.0, -5.0), (82.0, -5.0), (80.6, 1.4), (75.4, 1.4)]);
    if pot < 0.0 {
        return Some(hex(if y < -3.6 { 0x8a5f4c } else { 0x5a4038 }));
    }
    let leaf = [
        ((78.0, -5.0), (71.0, -14.0)),
        ((78.0, -5.0), (75.6, -18.0)),
        ((78.0, -5.0), (81.0, -17.0)),
        ((78.0, -5.0), (86.0, -12.0)),
    ]
    .map(|(a, b)| {
        let along = ((x - a.0).hypot(y - a.1) / 13.0).clamp(0.0, 1.0);
        segment(p, a, b) - 1.5 * (along * std::f32::consts::PI).sin().max(0.1)
    });
    if leaf.into_iter().fold(f32::MAX, f32::min) < 0.0 {
        return Some(hex(if x < 78.0 { 0x3d4a8c } else { 0x2a3468 }));
    }
    // A video recorder on the floor, whose clock nobody ever set.
    let deck = slab(p, (-6.0, 34.6), (19.0, 2.5), 0.5);
    if deck < 0.0 {
        return Some(hex(if y < 33.0 {
            0x4a3a52
        } else if slab(p, (-14.0, 34.4), (8.0, 0.9), 0.2) < 0.0 {
            0x0c0a16
        } else {
            0x241a30
        }));
    }
    None
}

fn set(p: Point) -> Rgb {
    let mut color = blend(hex(0x0c0a16), hex(0x171129), smooth(-40.0, 30.0, p.1));
    // The picture throws its colour on the wall and the floor.
    let spill = slab(p, (0.0, 1.0), (44.0, 28.0), 8.0);
    for (reach, amount) in [(22.0, 0.10), (13.0, 0.10), (6.0, 0.12)] {
        if spill < reach {
            color = blend(color, hex(0xb0527f), amount);
        }
    }
    if p.1 > 33.0 {
        color = blend(hex(0x1d1224), hex(0x0c0813), smooth(33.0, 42.0, p.1));
        let pool = ((p.0 + 5.0) / 50.0).hypot((p.1 - 34.0) / 7.0);
        if pool < 1.0 {
            color = blend(color, hex(0xb0527f), 0.24);
        }
    }
    let wire =
        segment(p, (1.0, -27.0), (-15.0, -41.0)).min(segment(p, (1.0, -27.0), (17.0, -41.0)));
    if wire < 0.45 {
        color = hex(0x7d7391);
    }
    if let Some(thing) = furniture(p) {
        color = thing;
    }
    let legs = segment(p, (-33.0, 28.0), (-37.0, 36.5)).min(segment(p, (33.0, 28.0), (37.0, 36.5)));
    if legs < 1.2 {
        color = hex(0x3b2a2c);
    }
    let body = slab(p, (0.0, 1.0), (45.0, 28.5), 6.0);
    if body < 0.0 {
        color = blend(hex(0x6d4f45), hex(0x3a2830), smooth(-28.0, 29.0, p.1));
        if body > -1.2 && p.1 < 0.0 {
            color = hex(0xb58a70);
        }
        // Veneer, with its grain running along it.
        let knot = noise(p.0 * 0.05, p.1 * 0.16 + 4.0) * 8.0;
        if (p.1 * 0.8 + knot).sin() > 0.72 {
            color = blend(color, hex(0x3a2830), 0.42);
        }
        // Controls: two dials over a grille.
        for y in [-15.0, -3.0] {
            let dial = disc(p, (34.5, y), 4.3);
            if dial < 0.0 {
                color = hex(if dial > -1.0 { 0x2a1c22 } else { 0xe6cdb0 });
            }
            let hand = segment(p, (34.5, y), (34.5 + y * 0.12, y - 3.0));
            if hand < 0.55 {
                color = hex(0x3a2830);
            }
        }
        let grille = slab(p, (34.5, 14.5), (5.4, 8.5), 1.0);
        if grille < 0.0 {
            color = hex(if (p.1 * 0.28).rem_euclid(1.0) < 0.5 {
                0x22161d
            } else {
                0x7c5b50
            });
        }
    }
    let bezel = glass(p);
    if bezel < 2.2 {
        color = hex(0x17101a);
    }
    color
}

/// Someone in profile, smoking, against a low pale sun.
fn smoker(p: Point) -> Rgb {
    let p = (p.0 - SCREEN.0, p.1 - SCREEN.1);
    let mut color = blend(hex(PINK), hex(0xffd9ae), smooth(-20.0, 20.0, p.1));
    if disc(p, (-15.0, -5.0), 11.5) < 0.0 {
        color = hex(CREAM);
    }
    // Printed dots, heavier toward the bottom.
    let (gx, gy) = (p.0.rem_euclid(3.0) - 1.5, p.1.rem_euclid(4.0) - 2.0);
    if p.1 > 3.0 && gx.hypot(gy) < 0.35 + smooth(-4.0, 22.0, p.1) * 0.8 {
        color = blend(color, hex(0xe0629a), 0.55);
    }
    let body = spline(
        &[
            (-1.5, 24.0),
            (1.0, 19.5),
            (6.6, 15.4),
            (8.8, 11.0),
            (17.0, 10.0),
            (19.0, 15.0),
            (28.0, 19.0),
            (35.0, 26.0),
            (16.0, 30.0),
        ],
        4,
    );
    let face = [
        (6.5, -15.0),
        (2.6, -11.5),
        (1.4, -8.0),
        (1.5, -6.2),
        (-0.4, -3.4),
        (-1.9, -1.3),
        (-1.6, -0.5),
        (0.2, 0.2),
        (-0.9, 1.5),
        (-0.3, 2.4),
        (0.3, 2.7),
        (-0.6, 3.7),
        (0.3, 4.9),
        (0.1, 6.6),
        (1.4, 8.3),
        (4.6, 9.0),
        (9.0, 7.4),
        (10.0, 12.0),
        (18.0, 12.0),
        (18.0, -12.0),
    ];
    if polygon(p, &body).min(polygon(p, &face)) < 0.0 {
        color = hex(0x5a6fe0);
    }
    // Shade under the jaw, then a bob with a blunt fringe.
    if polygon(
        p,
        &[
            (5.0, 9.2),
            (9.2, 7.2),
            (17.0, 7.0),
            (17.0, 13.5),
            (8.6, 12.5),
        ],
    ) < 0.0
    {
        color = hex(BLUE);
    }
    let hair = spline(
        &[
            (1.0, -7.6),
            (-0.6, -12.0),
            (3.4, -17.6),
            (10.5, -20.2),
            (18.0, -18.2),
            (22.0, -11.0),
            (23.0, -2.0),
            (25.4, 6.4),
            (20.0, 9.6),
            (13.0, 9.0),
            (7.4, 7.6),
            (9.6, 2.0),
            (8.6, -4.4),
            (6.0, -6.9),
        ],
        5,
    );
    let bob = polygon(p, &hair);
    if bob < 0.0 {
        color = hex(NIGHT);
    }
    // Light from the sun on her hair, the fringe and the turn of the bob.
    if bob < -1.2 && ((p.0 - 12.0).hypot(p.1 + 4.0) - 12.6).abs() < 0.75 && p.1 < -6.0 && p.0 < 15.0
    {
        color = hex(BLUE);
    }
    if bob < -0.8 && segment(p, (20.4, -6.0), (22.0, 5.0)) < 0.6 {
        color = hex(BLUE);
    }
    if bob > 0.0 && polygon(p, &face) < -0.2 && (p.0 - 5.6).hypot((p.1 - 0.6) * 1.3) < 1.7 {
        // A little colour in her cheek.
        color = hex(0xb06ad0);
    }
    if disc(p, (10.4, 9.6), 1.2) < 0.0 {
        color = hex(CREAM);
    }
    // A closed eye and a mouth.
    let lashes = segment(p, (2.3, -4.9), (5.8, -4.2)).min(segment(p, (2.3, -4.9), (1.2, -4.0)));
    if lashes < 0.45 || segment(p, (2.0, -7.0), (5.6, -7.0)) < 0.36 {
        color = hex(NIGHT);
    }
    if polygon(p, &[(-0.9, 1.6), (1.9, 2.5), (-0.5, 3.6)]) < 0.2 {
        color = hex(0xf2435f);
    }
    if segment(p, (-0.6, 2.6), (-8.2, 4.4)) < 0.5 {
        color = hex(if p.0 < -7.4 { 0xf2435f } else { CREAM });
    }
    color
}

/// An open window over the city, long after everyone has gone to bed.
fn window(p: Point) -> Rgb {
    let p = (p.0 - SCREEN.0, p.1 - SCREEN.1);
    let mut color = hex(0xffb3c9);
    let frame = slab(p, (0.0, -2.5), (17.5, 17.0), 0.6);
    if frame < 1.6 {
        color = hex(CREAM);
    }
    if frame < 0.0 {
        color = blend(hex(NIGHT), hex(0x5a6fe0), smooth(-18.0, 12.0, p.1));
        if disc(p, (8.0, -11.0), 4.2) < 0.0 && disc(p, (10.2, -12.2), 3.7) > 0.0 {
            color = hex(CREAM);
        }
        let block = (p.0 / 4.4).floor() as i32;
        let roof = 4.0 - (hash(block as u32 ^ 0x77) % 9) as f32;
        if p.1 > roof {
            color = hex(0x0f1340);
            let (wx, wy) = (p.0.rem_euclid(3.3), p.1.rem_euclid(3.6));
            let key = hash((p.0 / 3.3).floor() as u32 ^ ((p.1 / 3.6).floor() as u32) << 8);
            if (0.8..2.2).contains(&wx) && (1.0..2.6).contains(&wy) && key % 5 < 2 {
                color = hex(0xffc79c);
            }
        }
        if p.0.abs() < 0.7 || (p.1 + 2.0).abs() < 0.6 {
            color = hex(CREAM);
        }
    }
    if slab(p, (0.0, 15.8), (21.0, 1.4), 0.5) < 0.0 {
        color = hex(CREAM);
    }
    // Curtains, drawn back.
    let x = p.0.abs();
    let hem = 12.5 + smooth(-20.0, 16.0, p.1) * 5.0 + (p.1 * 0.35 + p.0.signum()).sin() * 0.8;
    if x > hem && x < 27.0 && p.1 < 17.5 {
        let fold = ((x - hem) * 0.9).sin();
        color = hex(if fold > 0.3 { 0xff7aa9 } else { 0xe0528a });
    }
    if p.1 < -19.6 {
        color = hex(BLUE);
    }
    color
}

fn blank(p: Point) -> Rgb {
    let p = (p.0 - SCREEN.0, p.1 - SCREEN.1);
    blend(hex(0x6c86ff), hex(0xff9ac1), smooth(-16.0, 20.0, p.1))
}

impl LateShow {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            room: Picture::flat(scheme),
            channels: std::array::from_fn(|_| Picture::flat(scheme)),
            channel: 0,
            shown: 0.0,
            snow: 0.35,
            tear: 0.0,
            swell: 0.0,
        }
    }

    fn smoke(&self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        let (ox, oy) = (SCREEN.0 - 8.6, SCREEN.1 + 3.6);
        let t = ctx.time;
        for strand in 0..2 {
            let lag = strand as f32 * 2.1;
            for step in 0..96 {
                let rise = step as f32 * 0.25;
                let drift = smooth(0.0, 20.0, rise);
                let x = ox
                    + (rise * 0.34 - t * 1.5 + lag).sin() * (0.3 + drift * 3.0)
                    + (rise * 0.13 - t * 0.6 + lag).cos() * drift * 2.6;
                let y = oy - rise;
                if glass((x, y)) > -1.0 || (strand == 1 && rise < 5.0) {
                    continue;
                }
                let light = 0.96 - drift * 0.12;
                f.speck(
                    (view.col(x) * 2.0) as i32,
                    (view.row(y) * 2.0) as i32,
                    tone(2, light),
                );
            }
        }
        let ember = 0.7 + 0.3 * (t * 1.1).sin().max(0.0) + ctx.audio.beat * 0.3;
        f.speck(
            (view.col(ox) * 2.0) as i32,
            (view.row(oy + 0.8) * 2.0) as i32,
            tone(3, ember),
        );
    }

    /// The cat sits with its back to the room. Only its tail and ears move.
    fn cat(f: &mut Frame, view: &View, t: f32) {
        let at = |p: Point| (p.0 + 57.0, p.1 - 36.0);
        let twitch = if (t * 0.31).fract() > 0.96 { 0.9 } else { 0.0 };
        let body = |p: Point| {
            let q = at(p);
            let haunch = ((q.0 / 6.4).hypot((q.1 + 5.0) / 6.2) - 1.0) * 6.0;
            let chest = ((q.0 - 0.9) / 4.3).hypot((q.1 + 11.0) / 6.4) * 4.3 - 4.3;
            let head = ((q.0 - 1.8) / 4.1).hypot((q.1 + 19.0) / 3.5) * 3.5 - 3.5;
            let ears = polygon(q, &[(-1.9, -20.4), (-2.3 - twitch, -25.6), (1.0, -22.0)])
                .min(polygon(q, &[(2.6, -22.0), (5.5, -25.6), (5.6, -20.4)]));
            haunch.min(chest).min(head).min(ears)
        };
        // The tail is a slow question mark along the floor.
        let sway = (t * 1.3).sin();
        let curl: [Point; 5] = [
            (-3.0, -3.0),
            (-9.0, -3.2),
            (-13.6, -4.6 - sway * 0.8),
            (-15.6 + sway * 0.6, -9.0 - sway * 1.2),
            (-13.0 + sway * 2.0, -13.0 - sway * 1.0),
        ];
        let tail = |p: Point| {
            let q = at(p);
            let near = curl.windows(2).map(|pair| segment(q, pair[0], pair[1]));
            near.fold(f32::MAX, f32::min) - 1.15
        };
        let area = (-75.0, 9.0, -48.0, 37.5);
        stamp(f, view, area, tail, |_| tone(4, 0.02));
        // The side toward the set catches its light.
        stamp(f, view, area, body, |_| tone(7, 0.42));
        let shade = |p: Point| body((p.0 + 1.3, p.1 - 0.5)).max(body(p));
        stamp(f, view, area, shade, |_| tone(4, 0.06));
    }

    /// A lit end flicked out of the window, turning as it falls.
    fn ember(&self, f: &mut Frame, view: &View, t: f32) {
        let age = t % 3.4;
        if -3.0 - age * 9.0 + age * age * 8.4 < 14.0 {
            for tail in 0..5 {
                let back = age - tail as f32 * 0.035;
                let (tx, ty) = (-9.0 + back * 7.0, -3.0 - back * 9.0 + back * back * 8.4);
                let ink = tone(3, 1.0 - tail as f32 * 0.17);
                f.speck(
                    (view.col(SCREEN.0 + tx) * 2.0) as i32,
                    (view.row(SCREEN.1 + ty) * 2.0) as i32,
                    ink,
                );
            }
        }
    }

    /// A paper heart made of dots that fatten toward its middle.
    fn heart(&self, f: &mut Frame, view: &View, t: f32) {
        let beat = (t * 1.15).fract();
        let thump = (-(beat * 9.0)).exp()
            + (-((beat - 0.26).max(0.0) * 9.0)).exp() * f32::from(u8::from(beat > 0.26)) * 0.7;
        let size = 1.0 + thump * 0.07 + self.swell * 0.10;
        let shape = |p: Point| {
            let (x, y) = ((p.0 - SCREEN.0).abs() / size, (p.1 - SCREEN.1 + 1.0) / size);
            // Two lobes and the point where they meet.
            let lobe = disc((x, y), (7.0, -5.4), 8.0);
            let cone = polygon(
                (x, y),
                &[
                    (-1.0, -7.0),
                    (7.0, -6.0),
                    (14.1, -1.8),
                    (0.0, 16.6),
                    (-1.0, 16.6),
                ],
            );
            lobe.min(cone)
        };
        let whole = (
            SCREEN.0 - GLASS.0,
            SCREEN.1 - GLASS.1,
            SCREEN.0 + GLASS.0,
            SCREEN.1 + GLASS.1,
        );
        // Each beat sends an outline drifting away from it.
        for lag in [0.0, 1.0] {
            let out = (beat + lag) * 8.0;
            let echo = |p: Point| {
                let ring = (shape(p) - out).abs() - 0.75 * (1.0 - out / 20.0);
                ring.max(glass(p) + 1.2)
            };
            stamp(f, view, whole, echo, |_| tone(2, 1.0 - out * 0.012));
        }
        stamp(f, view, whole, shape, |_| tone(3, 1.0));
        let shine = |p: Point| {
            let at = ((p.0 - SCREEN.0) / size, (p.1 - SCREEN.1 + 1.0) / size);
            segment(at, (-11.4, -5.4), (-9.0, -9.2)) - 1.1
        };
        stamp(f, view, whole, shine, |_| tone(0, 1.0));
    }
}

impl Piece for LateShow {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f).inset(0.90, 3.4);
        self.room.show(f, &view, set);
        // So slow a tail needs no more than a dozen poses a second.
        Self::cat(f, &view, (ctx.time * 12.0).floor() / 12.0);
        if view.unit > 0.8 && ctx.time.fract() < 0.55 {
            let (x, y) = (view.col(5.0) as i32, view.row(34.6) as i32);
            f.caption(x, y, "12:00", 5, tone(3, 0.95), ctx.config.ascii);
        }
        self.channels[0].prepare(&view, smoker);
        self.channels[1].prepare(&view, window);
        self.channels[2].prepare(&view, blank);

        self.shown += ctx.dt;
        self.snow = (self.snow - ctx.dt).max(0.0);
        if ctx.click.is_some() || self.shown > 11.0 {
            self.channel = (self.channel + 1) % self.channels.len();
            self.shown = 0.0;
            self.snow = 0.36;
        }
        self.swell = ease(self.swell, ctx.audio.bass, 8.0, ctx.dt);
        let pointer = ctx
            .mouse
            .filter(|at| glass(view.cell(*at)) < 0.0)
            .map(|(_, y)| y);
        self.tear = ease(
            self.tear,
            f32::from(u8::from(pointer.is_some())),
            6.0,
            ctx.dt,
        );

        // Show the channel through the curved glass.
        let picture = &self.channels[self.channel];
        let (x0, x1) = (view.col(SCREEN.0 - GLASS.0), view.col(SCREEN.0 + GLASS.0));
        let (y0, y1) = (view.row(SCREEN.1 - GLASS.1), view.row(SCREEN.1 + GLASS.1));
        let roll = (ctx.time * 11.0) as u32;
        for y in y0 as i32..=y1 as i32 {
            let near = pointer.map_or(0.0, |py| (1.0 - (y - py).abs() as f32 / 4.0).max(0.0));
            let shift = (near * self.tear * 4.0 * (ctx.time * 23.0 + y as f32).sin()) as i32;
            for x in x0 as i32..=x1 as i32 {
                let quarter = |i: i32| {
                    let (fx, fy) = ((i % 2) as f32 * 0.5 + 0.25, (i / 2) as f32 + 0.5);
                    glass(view.local(x as f32 + fx, y as f32 * 2.0 + fy)) < 0.0
                };
                let mask = (0..4).fold(0, |mask, i| mask | usize::from(quarter(i)) << i);
                if mask == 0 {
                    continue;
                }
                let cell = if self.snow > 0.0 {
                    let key = hash((x / 2) as u32 ^ (y as u32) << 9 ^ roll << 18);
                    Cell::solid(tone(2, (key % 6) as f32 * 0.16))
                } else {
                    let inside = glass(view.cell((x + shift, y))) < -0.4;
                    let from = if inside { x + shift } else { x };
                    picture.cell(from, y).unwrap_or(Cell::solid(tone(0, 0.5)))
                };
                let rim = f.cell(x, y).map_or(INK, Cell::base);
                f.set(
                    x,
                    y,
                    if mask == 15 {
                        cell
                    } else {
                        shape(mask, cell.base(), rim)
                    },
                );
            }
        }
        if self.snow == 0.0 {
            match self.channel {
                0 => self.smoke(f, &view, ctx),
                1 => self.ember(f, &view, self.shown),
                _ => self.heart(f, &view, self.shown),
            }
        }
    }
}
