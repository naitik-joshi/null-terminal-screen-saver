//! For Silent Hill 2. A man stands at a railing by a lake he cannot see. His
//! torch shows what the fog keeps. Click, and the place shows its other side.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, cloud, disc, ease, hex, noise, polygon, ramp, reveal, scale,
        segment, slab, smooth, stamp, strata,
    },
    scene::hash,
    terminal::Frame,
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

const MIST: usize = 0;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x23292b,
        [0xc4ccc8, 0x9fb0ae, 0xd8876a, 0x8a9896, 0xe6ebe6],
        &[
            (0x14191b, 0xa9b4b0),
            (0x2a281f, 0xf4ecd0),
            (0x0a0403, 0xa8431f),
            (0x120203, 0xc42a20),
            (0x0a0d0f, 0x3c474a),
            (0x12150e, 0x667052),
        ],
    )
}

const HAND: Point = (-10.0, 1.0);
const THING: f32 = 43.0;
const PROMENADE: f32 = 15.0;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Fog,
    Torch,
    Other,
}

pub struct Fog {
    fog: Picture,
    torch: Picture,
    other: Picture,
    aim: Point,
    turned: Option<(Point, f32)>,
    hiss: f32,
}

/// What waits out there: a tall body under a heavy, pointed helmet, with a
/// blade too long to carry.
fn thing(p: Point) -> f32 {
    let q = (p.0 - THING, p.1 - 4.0);
    let helmet = polygon(
        q,
        &[
            (-9.5, -9.5),
            (-1.0, -25.0),
            (3.0, -24.0),
            (7.0, -11.0),
            (4.5, -7.0),
            (-4.0, -6.0),
        ],
    );
    let body = polygon(
        q,
        &[
            (-4.0, -8.0),
            (4.6, -8.6),
            (6.4, -2.0),
            (4.8, 6.0),
            (7.4, 20.0),
            (-5.4, 20.0),
            (-3.8, 6.0),
            (-5.6, -2.0),
        ],
    );
    let arm = segment(q, (5.2, -6.0), (9.4, 4.0)) - 1.7;
    let hand = segment(q, (9.4, 4.0), (10.4, 8.0)) - 1.3;
    let knife = polygon(
        q,
        &[
            (9.2, 6.0),
            (12.4, 6.6),
            (22.6, 21.4),
            (17.4, 21.6),
            (11.0, 12.0),
        ],
    );
    helmet.min(body).min(arm).min(hand).min(knife)
}

fn man(p: Point) -> f32 {
    let q = (p.0 + 14.0, p.1);
    let head = disc(q, (0.0, -10.6), 2.5);
    let neck = slab(q, (0.0, -7.8), (1.3, 1.4), 0.0);
    let coat = polygon(
        q,
        &[
            (-1.8, -7.6),
            (1.8, -7.6),
            (4.9, -5.6),
            (5.4, 4.0),
            (4.2, 8.6),
            (-4.2, 8.6),
            (-5.4, 4.0),
            (-4.9, -5.6),
        ],
    );
    let legs =
        segment(q, (-2.0, 8.0), (-2.3, 21.0)).min(segment(q, (2.0, 8.0), (2.3, 21.0))) - 1.75;
    let shoes = slab(q, (0.0, 21.8), (4.4, 1.0), 0.5);
    head.min(neck).min(coat).min(legs).min(shoes)
}

fn branches() -> Vec<(Point, Point, f32)> {
    let mut all = Vec::new();
    let mut open = vec![((-60.0, 22.0), -1.52_f32, 19.0_f32, 1.9_f32, 0_u32)];
    while let Some((from, angle, length, width, depth)) = open.pop() {
        let to = (from.0 + angle.cos() * length, from.1 + angle.sin() * length);
        all.push((from, to, width));
        if depth < 5 {
            let key = hash(all.len() as u32 * 31);
            let lean = (key % 100) as f32 / 260.0;
            for side in [-1.0, 1.0] {
                open.push((
                    to,
                    angle + side * (0.34 + lean),
                    length * 0.70,
                    width * 0.62,
                    depth + 1,
                ));
            }
        }
    }
    all
}

fn lakeside(p: Point, side: Side, tree: &[(Point, Point, f32)]) -> Rgb {
    let (x, y) = p;
    let other = side == Side::Other;
    let rust = |light: f32| ramp(0x0a0403, 0xa8431f, light);
    let mist = |light: f32| ramp(0x14191b, 0xa9b4b0, light);
    let mut color = if other {
        // Sheets of rusted plate, streaked where water has run down them.
        let plate = (
            (x / 21.0).floor() as i32,
            ((y + 50.0) / 19.0).floor() as i32,
        );
        let seam = (x / 21.0)
            .rem_euclid(1.0)
            .min((y + 50.0).rem_euclid(19.0) / 19.0);
        let streak = noise(x * 0.42, y * 0.045 + plate.0 as f32 * 7.0);
        let worn = cloud(x * 0.06, y * 0.09, 3);
        let light = 0.10 + streak * 0.20 + smooth(0.50, 0.66, worn) * 0.30;
        let light = (light * 9.0).round() / 9.0;
        if seam < 0.045 {
            rust(0.0)
        } else if streak > 0.80 && worn > 0.48 {
            hex(0x5c0f0e)
        } else {
            rust(light)
        }
    } else {
        let glow = 0.40 + 0.20 * smooth(-40.0, 2.0, y) - 0.14 * smooth(4.0, 16.0, y);
        mist(glow)
    };
    if !other {
        // The far shore is barely a change in the grey.
        let shore = -1.0 - cloud(x * 0.05 + 3.0, 1.0, 3) * 7.0;
        if y > shore && y < 2.4 {
            color = mist(0.50);
        }
    }
    // The thing in the fog. By daylight it could be a trick of the eye.
    let lurking = thing(if other { (p.0 + 7.0, p.1) } else { p });
    if lurking < 0.0 {
        let helmet = y < -3.0;
        color = match side {
            Side::Fog => mist(0.49),
            Side::Torch => hex(if helmet { 0x5c2413 } else { 0x2a281f }),
            Side::Other if helmet => {
                let face = segment(p, (THING - 15.5, -5.0), (THING - 7.0, -20.0));
                rust(if face < 2.6 { 1.0 } else { 0.62 })
            }
            Side::Other => hex(0x1c0504),
        };
    }
    if y > PROMENADE {
        let near = smooth(PROMENADE, 42.0, y);
        color = if other {
            // The road is a grating now, with nothing under it.
            let bar = (x * (1.0 - near * 0.3) / 3.4).rem_euclid(1.0) < 0.24
                || (y - PROMENADE).rem_euclid(5.0) < 0.9;
            if bar {
                rust(0.46 - near * 0.2)
            } else {
                hex(0x0a0403)
            }
        } else {
            let kerb = y < PROMENADE + 1.2;
            mist(if kerb { 0.44 } else { 0.24 - near * 0.17 })
        };
        // Long shadowless joints in the paving.
        if !other && ((x - 4.0) / (1.0 + near * 2.2) / 15.0).rem_euclid(1.0) < 0.025 {
            color = mist(0.24 - near * 0.17 - 0.07);
        }
    }
    let dark = if other { hex(0x0a0403) } else { hex(0x1b2224) };
    // A lamp that still works, for whatever reason.
    let bulb = (24.0, -23.0);
    let ring = disc(p, bulb, 0.0);
    if !other && ring < 11.0 && lurking > 0.0 && y < PROMENADE {
        color = ramp(0x2a281f, 0xf4ecd0, if ring < 6.0 { 0.58 } else { 0.46 });
    }
    let pole = segment(p, (17.0, 24.0), (17.0, -22.0)) - 0.75;
    let hook =
        segment(p, (17.0, -22.0), (19.5, -27.0)).min(segment(p, (19.5, -27.0), (24.0, -26.6)))
            - 0.6;
    let foot = slab(p, (17.0, 23.5), (1.7, 2.0), 0.3);
    if pole.min(hook).min(foot) < 0.0 {
        color = dark;
    }
    if slab(p, (24.0, -25.2), (2.7, 1.0), 0.4) < 0.0 {
        color = dark;
    }
    if disc(p, bulb, 1.9) < 0.0 {
        color = hex(if other { 0xc42a20 } else { 0xf4ecd0 });
    }
    let post = (x / 9.0).rem_euclid(1.0) < 0.13 && y > 3.0 && y < PROMENADE + 2.4;
    let rail = (y - 3.4).abs() < 0.75 || (y - 9.4).abs() < 0.45;
    if post || rail {
        color = dark;
    }
    let bark = tree
        .iter()
        .map(|&(a, b, width)| segment(p, a, b) - width)
        .fold(f32::MAX, f32::min);
    if bark < 0.0 {
        color = if other { hex(0x1c0504) } else { mist(0.10) };
    }
    if side == Side::Torch {
        // Lit fog is brighter than anything standing in it, and warmer.
        if lurking > 0.0 {
            let grey = (color[0] + color[1] + color[2]) / 3.0;
            color = ramp(0x2a281f, 0xf4ecd0, grey * 1.15);
        }
    }
    let body = man(p);
    if body < 0.0 {
        let q = (x + 14.0, y);
        color = if q.1 < -8.2 {
            hex(if q.1 < -9.6 { 0x3a3426 } else { 0x8c7a62 })
        } else if q.1 < 8.6 {
            // An old green field jacket.
            let seam = q.0.abs() < 0.4 || (q.0.abs() - 3.5).abs() < 0.35 && q.1 > -4.0;
            hex(if seam {
                0x2c3122
            } else if q.0 < 0.0 {
                0x4a5239
            } else {
                0x586145
            })
        } else {
            hex(0x1b2224)
        };
        if other {
            color = scale(color, 0.72);
        }
    }
    color
}

impl Fog {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            fog: Picture::flat(scheme),
            torch: Picture::flat(scheme),
            other: Picture::flat(scheme),
            aim: (30.0, 6.0),
            turned: None,
            hiss: 0.0,
        }
    }

    /// Banks of fog slide past each other, wide and slow.
    fn bank(f: &mut Frame, view: &View, t: f32, level: f32, pace: f32, light: f32) {
        for col in 0..f.w {
            let x = view.local(col as f32 + 0.5, 0.0).0 + t * pace;
            let top = (x * 0.043).sin() * 2.2 + (x * 0.097 + 2.0).sin() * 1.1;
            let low = (x * 0.036 + 4.0).sin() * 1.8 - (x * 0.081).sin() * 0.9;
            let thick = (2.3 + (x * 0.021 + level).sin() * 2.4).max(0.0);
            if thick > 0.3 {
                let ink = tone(MIST, light);
                let (a, b) = (level + top - thick, level + low + thick);
                if a < b {
                    strata(f, col, &[(view.row(a), ink), (view.row(b), INK)]);
                }
            }
        }
    }
}

impl Piece for Fog {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        let fresh = self.fog.show(f, &view, |_| [0.0; 3]) || self.torch.cell(0, 0).is_none();
        if fresh {
            let tree = branches();
            self.fog.repaint(&view, |p| lakeside(p, Side::Fog, &tree));
            self.torch
                .repaint(&view, |p| lakeside(p, Side::Torch, &tree));
            self.other
                .repaint(&view, |p| lakeside(p, Side::Other, &tree));
            self.fog.front(&view, |p| {
                let rail = p.1 > 2.4 && p.1 < PROMENADE + 2.4;
                let lamp = (p.0 - 17.0).abs() < 1.6 && p.1 > -28.0;
                rail || lamp || man(p) < 0.6 || p.1 > PROMENADE || p.0 < -38.0
            });
            self.fog.show(f, &view, |_| [0.0; 3]);
        }
        let t = ctx.time;
        if let Some(at) = ctx.click {
            self.turned = Some((view.cell(at), 0.0));
        }
        self.turned = self
            .turned
            .map(|(at, age)| (at, age + ctx.dt))
            .filter(|(_, age)| *age < 7.5);

        let push = 1.0 + ctx.audio.energy * 1.6;
        Self::bank(f, &view, t * push, -6.0, 2.6, 0.58);
        self.fog.cover(f);

        // He looks around by himself, slowly, as if he had heard something.
        let idle = (
            34.0 + (t * 0.23).sin() * 24.0,
            0.0 + (t * 0.37).sin() * 12.0,
        );
        let aim = ctx.mouse.map_or(idle, |at| view.cell(at));
        let rate = if ctx.mouse.is_some() { 7.0 } else { 1.0 };
        self.aim = (
            ease(self.aim.0, aim.0, rate, ctx.dt),
            ease(self.aim.1, aim.1, rate, ctx.dt),
        );
        let (dx, dy) = (self.aim.0 - HAND.0, self.aim.1 - HAND.1);
        let long = dx.hypot(dy).max(8.0);
        let reach = long + 14.0;
        let wide = 0.20 + ctx.audio.beat * 0.05;
        reveal(f, &view, &self.torch, |p| {
            let (px, py) = (p.0 - HAND.0, p.1 - HAND.1);
            let along = (px * dx + py * dy) / long;
            let across = (px * dy - py * dx).abs() / long;
            let end = (along - reach * 0.86).max(0.0) / (reach * 0.14);
            along > 1.0 && end < 1.0 && across < (0.8 + along * wide) * (1.0 - end * end).sqrt()
        });
        Self::bank(f, &view, t * push + 40.0, 27.0, -4.2, 0.33);
        Self::bank(f, &view, t * push + 90.0, 37.0, 6.0, 0.24);

        if let Some((at, age)) = self.turned {
            // It spreads like rust, and peels away again the same way.
            let wide = if age < 5.2 {
                age * 105.0
            } else {
                (7.5 - age) * 92.0
            };
            reveal(f, &view, &self.other, |p| {
                let ragged = (noise(p.0 * 0.16, p.1 * 0.16) - 0.5) * 26.0;
                disc(p, at, wide) + ragged < 0.0
            });
        }

        // The radio hisses when the light comes near what it should not.
        let close = (-((self.aim.0 - THING) / 15.0).powi(2)).exp();
        let heard = close.max(f32::from(u8::from(self.turned.is_some())) * 0.8);
        self.hiss = ease(self.hiss, heard, 4.0, ctx.dt);
        let roll = (t * 20.0) as u32;
        let count = (self.hiss * self.hiss * (f.w * f.h) as f32 / 46.0) as u32;
        for i in 0..count {
            let key = hash(i * 7 + roll * 1031);
            let (x, y) = (key as i32 as u32 % f.w as u32, (key >> 16) % f.h as u32);
            let glyph = ['·', ':', '.', '-'][(key >> 12 & 3) as usize];
            f.over(x as i32, y as i32, glyph, tone(1, 0.85));
        }
        // A small red light on his chest keeps time with the music.
        if ctx.audio.beat > 0.15 || self.hiss > 0.3 {
            let area = (-14.0, -4.0, -8.0, 2.0);
            stamp(
                f,
                &view,
                area,
                |p| disc(p, (-10.6, -1.4), 0.9),
                |_| tone(3, 0.6 + ctx.audio.beat * 0.4),
            );
        }
    }
}
