//! For God of War. A frost axe stands in the snow under a northern sky, and the
//! serpent that circles the world looks down at two travellers. Click anywhere to
//! throw the axe there, and it comes back to where it stood.

use crate::{
    canvas::{
        Decal, Picture, Point, Rgb, Stencil, View, blend, cloud, disc, ease, hex, lerp, polygon,
        ramp, segment, slab, smooth, spline, stamp, strata, turn,
    },
    scene::hash,
    terminal::Frame,
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

const AURORA: usize = 0;
const RUNE: usize = 1;
const SNOW: usize = 2;
const SCALES: usize = 8;
const EYE: usize = 9;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x060b16,
        [0x9fdcf2, 0x6fe3c4, 0xe5b27c, 0x7f9cc4, 0xeaf6fb],
        &[
            (0x0a1a26, 0x4fe6b4),
            (0x06323e, 0x86f4ff),
            (0x1a2f48, 0xe8f4fb),
            (0x060b16, 0x25476a),
            (0x0a101c, 0x2c4156),
            (0x14181d, 0xdfe9ef),
            (0x1a100b, 0x93603a),
            (0x0c0f14, 0x5a6d7c),
            (0x081820, 0x6fa3a0),
            (0x2a1a08, 0xffd98a),
            (0x1c0708, 0xc8453c),
        ],
    )
}

/// Where the axe stands, as the joint of its head and how far it leans.
const HOME: Point = (-5.0, -15.0);
const LEAN: f32 = -0.20;
const GROUND: f32 = 23.0;
const REACH: f32 = 46.0;
/// Where the two travellers stand.
const MAN: f32 = 25.0;
const BOY: f32 = 36.0;

enum Flight {
    Resting,
    Out(f32),
    Stuck(f32),
    Back(f32),
}

pub struct Leviathan {
    picture: Picture,
    blade: Vec<Point>,
    rest: Option<(View, [Stencil; 4])>,
    flight: Flight,
    target: Point,
    frost: Option<(Point, f32)>,
    wind: f32,
    blown: f32,
    rise: f32,
    flare: f32,
    gaze: f32,
    jaw: f32,
    body: Decal,
    tick: Option<(i64, View)>,
    /// Hills, trees and people stand in front of the serpent.
    hills: Vec<i32>,
}

fn ridge(x: f32, seed: f32, rough: f32) -> f32 {
    (cloud(x * rough + seed, seed * 3.0, 4) - 0.5) * 2.0
}

fn far_ridge(x: f32) -> f32 {
    2.0 - ridge(x, 11.0, 0.030) * 15.0 - (1.0 - (x / 48.0).powi(2)).max(0.0) * 4.0
}

/// Where the snow field begins, with a mound around the axe.
fn field(x: f32) -> f32 {
    GROUND + 1.6 * (x * 0.045 + 0.6).sin() - 4.5 * (-((x + 1.0) / 15.0).powi(2)).exp()
}

fn near_ridge(x: f32) -> f32 {
    15.0 - ridge(x, 47.0, 0.050) * 9.0 - 15.5 * (-((x - 28.0) / 16.0).powi(2)).exp()
}

/// One pine for every five units along the edge of the snow field.
fn pine(p: Point) -> bool {
    let (x, y) = p;
    let tree = (x / 5.2).round();
    let key = hash(tree as i32 as u32 ^ 0xa5);
    let tall = 6.0 + (key % 9) as f32;
    let (tx, foot) = (x - tree * 5.2 - ((key >> 8) % 3) as f32 + 1.0, GROUND + 1.0);
    let up = (foot - y) / tall;
    let tier = (up * 4.0).fract() * 0.42 + 0.62;
    let open = x.abs() < 20.0 || (MAN - 9.0..BOY + 9.0).contains(&x);
    !open && (0.0..1.0).contains(&up) && tx.abs() < (1.0 - up) * 2.7 * tier + 0.25
}

/// A broad man and a small boy, seen from behind as they look up.
fn travellers(p: Point) -> Option<Rgb> {
    let q = (p.0 - MAN, p.1 - field(MAN) - 1.6);
    if q.0.abs() < 9.0 && q.1 > -21.0 && q.1 < 1.0 {
        let skin = |light: f32| Some(ramp(0x1a2f48, 0xe8f4fb, light));
        let hide = |light: f32| Some(ramp(0x1a100b, 0x93603a, light));
        let iron = |light: f32| Some(ramp(0x14181d, 0xdfe9ef, light));
        let head = disc(q, (0.0, -17.4), 1.75);
        let back = polygon(
            q,
            &[
                (-2.9, -8.0),
                (-4.9, -13.8),
                (-3.6, -15.4),
                (-1.2, -16.2),
                (1.2, -16.2),
                (3.6, -15.4),
                (4.9, -13.8),
                (2.9, -8.0),
            ],
        );
        // Red war paint runs over his head and down one side of his back.
        let paint =
            segment(q, (-0.9, -19.0), (-1.0, -15.6)).min(segment(q, (-1.0, -15.6), (-3.0, -9.0)));
        let guard = disc(q, (5.0, -14.2), 2.3).max(-disc(q, (3.4, -12.0), 1.6));
        if guard < 0.0 {
            return iron(if q.1 < -14.8 { 0.55 } else { 0.28 });
        }
        if segment(q, (-3.6, -14.6), (3.2, -8.2)) < 0.55 && back < 0.0 {
            return hide(0.50);
        }
        if head.min(back) < 0.0 {
            return if paint < 0.62 {
                Some(hex(0xc8453c))
            } else {
                skin(if q.0 < 0.6 { 0.86 } else { 0.58 })
            };
        }
        let arms = segment(q, (-5.0, -13.6), (-6.0, -9.6))
            .min(segment(q, (-6.0, -9.6), (-5.2, -6.0)))
            .min(segment(q, (5.0, -13.6), (6.0, -9.6)))
            .min(segment(q, (6.0, -9.6), (5.2, -6.0)));
        if arms < 1.15 {
            let wrapped = q.1 > -9.4;
            return if wrapped {
                hide(0.72)
            } else {
                skin(if q.0 < 0.0 { 0.80 } else { 0.50 })
            };
        }
        let skirt = polygon(q, &[(-3.5, -8.6), (3.5, -8.6), (4.0, -3.4), (-4.0, -3.4)]);
        if skirt < 0.0 {
            let strip = (q.0 * 0.9).fract().abs() < 0.3;
            return hide(if q.1 < -7.4 {
                1.0
            } else if strip {
                0.26
            } else {
                0.48
            });
        }
        if segment((q.0.abs(), q.1), (1.9, -4.0), (2.2, 0.0)) < 1.25 {
            return hide(if q.1 > -2.2 { 0.20 } else { 0.36 });
        }
    }
    let q = (p.0 - BOY, p.1 - field(BOY) - 1.6);
    if q.0.abs() < 9.0 && q.1 > -15.0 && q.1 < 1.0 {
        let hide = |light: f32| Some(ramp(0x1a100b, 0x93603a, light));
        let bow = (disc(q, (1.6, -6.4), 5.4).abs() < 0.42 && q.0 > 4.2)
            || (q.0 - 4.2).abs() < 0.22 && (q.1 + 6.4).abs() < 4.6;
        if bow {
            return hide(1.0);
        }
        // A quiver across his back, feathers up.
        let quiver = segment(q, (-1.9, -10.2), (1.2, -5.0)) - 0.85;
        if quiver < 0.0 {
            return if q.1 < -9.2 {
                Some(hex(0xe8f4fb))
            } else {
                hide(0.30)
            };
        }
        if disc(q, (0.0, -11.3), 1.6) < 0.0 {
            return hide(if q.1 > -10.6 { 0.95 } else { 0.58 });
        }
        let tunic = polygon(q, &[(-2.0, -9.8), (2.0, -9.8), (2.5, -3.6), (-2.5, -3.6)]);
        let arms = segment((q.0.abs(), q.1), (2.3, -9.0), (3.3, -5.4)) - 0.75;
        if tunic.min(arms) < 0.0 {
            return Some(ramp(
                0x14181d,
                0xdfe9ef,
                if q.1 > -4.6 { 0.24 } else { 0.42 },
            ));
        }
        if segment((q.0.abs(), q.1), (1.1, -3.6), (1.2, 0.0)) < 0.85 {
            return hide(0.22);
        }
    }
    None
}

fn land(p: Point) -> Rgb {
    if let Some(color) = travellers(p) {
        return color;
    }
    let (x, y) = p;
    let mut color = blend(hex(0x060b16), hex(0x25476a), smooth(-26.0, 20.0, y) * 0.8);
    // Two ranges, the far one pale with snow on every face that looks left.
    let far = far_ridge(x);
    if y > far {
        let slope = ridge(x + 1.2, 11.0, 0.030) - ridge(x - 1.2, 11.0, 0.030);
        let cap = y - far < 5.5 + (x * 0.9).sin() * 1.6 + (x * 2.3).sin();
        color = hex(match (cap, slope > 0.0) {
            (true, true) => 0x7d9fbd,
            (true, false) => 0x46637f,
            _ => 0x263a4f,
        });
    }
    if y > near_ridge(x) {
        color = hex(0x131f2e);
    }
    if pine(p) {
        color = hex(0x0a121d);
    }
    let snow = field(x);
    if y > snow {
        let shade = |light: f32| ramp(0x1a2f48, 0xe8f4fb, light);
        let light = 0.78 - 0.58 * smooth(snow, snow + 19.0, y);
        color = shade(light);
        // Long soft drifts.
        let drift = (x * 0.05 + (y - snow) * 0.35 + cloud(x * 0.04, y * 0.1, 2) * 3.0).sin();
        if drift > 0.72 {
            color = shade(light * 0.72);
        }
        // Their footprints lead back out of the picture.
        let along = (y - field(MAN) - 2.0) / 20.0;
        if (0.0..1.0).contains(&along) {
            let step = (along.sqrt() * 15.0).floor();
            let at = ((step + 0.5) / 15.0).powi(2);
            let side = if step as i32 % 2 == 0 { 1.0 } else { -1.0 };
            let size = 0.55 + at * 0.85;
            let foot = (
                MAN + 1.0 + at * 30.0 + side * (1.2 + at * 2.4),
                field(MAN) + 2.0 + at * 20.0,
            );
            if ((x - foot.0) / 1.5).hypot(y - foot.1) < size {
                color = shade(light * 0.52);
            }
        }
        if y - snow < 0.9 {
            color = hex(0xe8f4fb);
        }
    }
    color
}

/// A length of the serpent: a soft line through these points, as thick as the
/// third number says.
struct Coil(Vec<(Point, f32)>);

/// Where a point is on a coil: how far outside it, how far along it, and how
/// far across, from -1 on its back to 1 on its belly.
type Place = (f32, f32, f32);

impl Coil {
    fn new(joints: &[(f32, f32, f32)], time: f32) -> Self {
        // Each joint rides a slow swell, a little after the one before it.
        let at = |i: usize| {
            let (x, y, thick) = joints[i.min(joints.len() - 1)];
            let swell = (time * 0.42 - i as f32 * 1.1 + x * 0.03).sin();
            (x + swell * 0.5, y + swell * 0.9, thick)
        };
        let mut line = Vec::new();
        for i in 0..joints.len() - 1 {
            let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
            for step in 0..5 {
                let t = step as f32 / 5.0;
                let curve = |a: f32, b: f32, c: f32, d: f32| {
                    0.5 * (2.0 * b
                        + (c - a) * t
                        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                        + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                };
                line.push((
                    (curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1)),
                    lerp(b.2, c.2, t),
                ));
            }
        }
        let end = at(joints.len() - 1);
        line.push(((end.0, end.1), end.2));
        Self(line)
    }

    fn place(&self, p: Point) -> Place {
        let mut best = (f32::MAX, 0.0, 0.0);
        let mut along = 0.0;
        for pair in self.0.windows(2) {
            let ((a, thick), (b, next)) = (pair[0], pair[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = dx.hypot(dy).max(0.01);
            let (px, py) = (p.0 - a.0, p.1 - a.1);
            let t = ((px * dx + py * dy) / (length * length)).clamp(0.0, 1.0);
            let radius = lerp(thick, next, t);
            let (ox, oy) = (px - dx * t, py - dy * t);
            let away = (ox * ox + oy * oy).sqrt() - radius;
            if away < best.0 {
                let side = (dx * py - dy * px) / length / radius;
                best = (away, along + t * length, side);
            }
            along += length;
        }
        best
    }

    fn area(&self) -> (f32, f32, f32, f32) {
        self.0.iter().fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(l, t, r, b), &((x, y), thick)| {
                let pad = thick + 3.0;
                (
                    l.min(x - pad),
                    t.min(y - pad),
                    r.max(x + pad),
                    b.max(y + pad),
                )
            },
        )
    }
}

/// Fins stand along its back.
fn finned((away, along, side): Place) -> f32 {
    let fin = (along / 7.0).fract();
    away - (1.0 - fin) * 3.2 * smooth(-0.60, -0.95, side)
}

fn scales((away, along, side): Place, depth: f32) -> f32 {
    // Rings that bow toward the tail, a pale belly and light along the back.
    let ring = (along / 7.0 + side * side * 0.22).fract() < 0.24;
    let light = if away > -1.0 && side < -0.2 {
        0.86
    } else if side > 0.50 {
        if ring { 0.26 } else { 0.52 }
    } else if ring {
        0.14
    } else {
        0.36
    };
    light * depth
}

impl Leviathan {
    pub fn new(scheme: &Scheme) -> Self {
        let edge = spline(
            &[
                (1.6, -5.2),
                (-4.0, -6.6),
                (-10.0, -9.8),
                (-15.4, -14.0),
                (-18.6, -6.0),
                (-19.0, 3.0),
                (-16.4, 11.0),
                (-12.6, 15.6),
                (-11.2, 8.8),
                (-7.4, 4.8),
                (-2.4, 4.6),
                (1.6, 5.4),
            ],
            5,
        );
        Self {
            picture: Picture::flat(scheme),
            blade: edge,
            rest: None,
            flight: Flight::Resting,
            target: HOME,
            frost: None,
            wind: 0.0,
            blown: 0.0,
            rise: 0.0,
            flare: 0.0,
            gaze: 0.0,
            jaw: 0.0,
            body: Decal::default(),
            tick: None,
            hills: Vec::new(),
        }
    }

    fn pose(&self) -> (Point, f32) {
        let arc = |t: f32, lift: f32| {
            let sway = (t * std::f32::consts::PI).sin();
            (
                lerp(HOME.0, self.target.0, t),
                lerp(HOME.1, self.target.1, t) - sway * lift,
            )
        };
        match self.flight {
            Flight::Resting => (HOME, LEAN),
            Flight::Out(age) => {
                let t = age / 0.42;
                (arc(t, 9.0), LEAN - t * std::f32::consts::TAU * 2.0)
            }
            Flight::Stuck(age) => {
                let shiver = (age * 60.0).sin() * (-age * 9.0).exp() * 0.12;
                (self.target, LEAN - 0.35 + shiver)
            }
            Flight::Back(age) => {
                // It starts slowly and arrives fast.
                let t = (age / 0.55).powf(1.8);
                (
                    arc(1.0 - t, -7.0),
                    LEAN + (1.0 - t) * std::f32::consts::TAU * 2.0,
                )
            }
        }
    }

    fn fly(&mut self, ctx: &SceneFrame<'_>, view: &View) {
        if let (Some(at), Flight::Resting) = (ctx.click, &self.flight) {
            self.target = view.cell(at);
            self.flight = Flight::Out(0.0);
        }
        let dt = ctx.dt;
        self.flight = match self.flight {
            Flight::Resting => Flight::Resting,
            Flight::Out(age) if age + dt < 0.42 => Flight::Out(age + dt),
            Flight::Out(_) => {
                // Frost spreads from where the edge bites.
                let bite = turn((-15.0, 1.0), LEAN - 0.35);
                let at = (self.target.0 + bite.0, self.target.1 + bite.1);
                self.frost = Some((at, 0.0));
                self.flare = 1.0;
                Flight::Stuck(0.0)
            }
            Flight::Stuck(age) if age + dt < 0.65 => Flight::Stuck(age + dt),
            Flight::Stuck(_) => Flight::Back(0.0),
            Flight::Back(age) if age + dt < 0.55 => Flight::Back(age + dt),
            Flight::Back(_) => {
                self.frost = Some(((HOME.0 + 6.0, GROUND - 3.0), 0.0));
                self.flare = 1.0;
                Flight::Resting
            }
        };
        self.frost = self
            .frost
            .map(|(at, age)| (at, age + dt))
            .filter(|(_, age)| *age < 0.9);
        self.flare = ease(self.flare, 0.0, 1.6, dt);
    }

    fn axe(&mut self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        let (joint, angle) = self.pose();
        let place = |p: Point| turn((p.0 - joint.0, p.1 - joint.1), -angle);
        let resting = matches!(self.flight, Flight::Resting);
        let whole = |r: f32| (joint.0 - r, joint.1 - r, joint.0 + r, joint.1 + r);
        let snow = |p: Point| {
            if resting {
                p.1 - GROUND + 1.6 + (p.0 * 1.3).sin() * 0.5
            } else {
                -9.0
            }
        };
        // The haft, its leather grip and the pommel.
        let haft = |p: Point| {
            let q = place(p);
            slab(q, (0.0, REACH * 0.5 - 4.0), (1.35, REACH * 0.5 + 4.0), 0.6).max(snow(p))
        };
        let leather = |p| {
            let (x, y) = place(p);
            let wrap = y > 15.0 && y < 33.0 && ((y + x * 0.9) * 0.34).fract() > 0.5;
            tone(
                6,
                if wrap {
                    0.28
                } else if x < 0.0 {
                    0.95
                } else {
                    0.66
                },
            )
        };
        let collars = |p: Point| {
            let q = place(p);
            let nearest = [6.6, 14.0, 34.0].map(|y| slab(q, (0.0, y), (2.0, 0.9), 0.3));
            nearest.into_iter().fold(f32::MAX, f32::min).max(snow(p))
        };
        // The head: dark iron, a bright ground edge, and a short spike behind.
        let head = |p: Point| {
            let q = place(p);
            let poll = polygon(
                q,
                &[(1.0, -4.6), (6.4, -3.4), (7.4, 0.2), (6.0, 3.8), (1.0, 4.8)],
            );
            polygon(q, &self.blade).min(poll)
        };
        let edge = |q: Point| {
            // Distance in from the cutting side, which bows out to the left.
            q.0 + 18.8 - ((q.1 - 0.6) / 15.0).powi(2) * 4.2
        };
        let steel = |p| {
            let q = place(p);
            tone(
                5,
                match edge(q) {
                    d if d < 2.0 => 1.0,
                    d if d < 3.8 => 0.70,
                    d if d < 4.9 => 0.16,
                    // A groove follows the outline, just inside it.
                    _ if (-2.0..-1.1).contains(&polygon(q, &self.blade)) => 0.66,
                    _ if q.1 < -4.4 + q.0 * 0.28 => 0.46,
                    _ => 0.30,
                },
            )
        };
        // Runes breathe, and burn when the axe is moving.
        let moving = f32::from(u8::from(!resting));
        let breath = 0.66 + (ctx.time * 1.3).sin() * 0.16;
        let glow = (breath + ctx.audio.bass * 0.5 + self.flare * 0.6 + moving * 0.5).min(1.0);
        const RUNES: [(Point, Point); 11] = [
            ((-12.4, -7.4), (-12.4, -2.4)),
            ((-12.4, -7.4), (-10.0, -5.6)),
            ((-12.4, -4.6), (-10.4, -3.2)),
            ((-13.0, 0.4), (-13.0, 5.2)),
            ((-13.0, 2.8), (-10.6, 0.4)),
            ((-13.0, 2.8), (-10.8, 5.0)),
            ((-7.6, -4.2), (-5.4, -1.4)),
            ((-5.4, -1.4), (-7.6, 1.6)),
            ((-3.4, -4.0), (-3.4, 2.0)),
            ((-3.4, -1.0), (-1.2, -2.8)),
            ((3.4, -1.8), (3.4, 2.0)),
        ];
        let runes = |p: Point| {
            let q = place(p);
            RUNES
                .iter()
                .map(|&(a, b)| segment(q, a, b))
                .fold(f32::MAX, f32::min)
                - 0.52
        };
        // Standing in the snow it never changes shape, so its outline is kept.
        let kept = self.rest.take().filter(|(seen, _)| resting && seen == view);
        let parts = kept.map_or_else(
            || {
                [
                    Stencil::cut(view, whole(REACH + 2.0), haft),
                    Stencil::cut(view, whole(REACH + 2.0), collars),
                    Stencil::cut(view, whole(24.0), head),
                    Stencil::cut(view, whole(24.0), runes),
                ]
            },
            |(_, parts)| parts,
        );
        parts[0].lay(f, view, leather);
        parts[1].lay(f, view, |_| tone(5, 0.62));
        parts[2].lay(f, view, steel);
        parts[3].lay(f, view, |_| tone(RUNE, (glow * 10.0).round() / 10.0));
        if resting {
            self.rest = Some((*view, parts));
        }
    }

    fn sky(&mut self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        self.rise = ease(
            self.rise,
            ctx.audio.energy * 0.9 + self.flare * 0.8,
            3.0,
            ctx.dt,
        );
        let t = ctx.time;
        // Two veils. Each fades upward through three flat steps of light.
        for (veil, (level, pace)) in [(-19.0, 0.16), (-10.0, 0.11)].into_iter().enumerate() {
            let side = veil as f32;
            for col in 0..f.w {
                let x = view.local(col as f32 + 0.5, 0.0).0;
                let fold = (x * 0.040 + t * pace + side * 2.4).sin() * 5.2
                    + (x * 0.105 - t * pace * 1.7 + side).sin() * 2.1;
                let shine = 0.5 + 0.5 * (x * 0.062 - t * 0.21 + side * 1.9).sin();
                let tall = (5.0 + shine * 11.0) * (0.85 + self.rise * 0.9);
                let foot = level + fold;
                let bright = 0.34 + self.rise * 0.34 - side * 0.10;
                let step = |i: usize| tone(AURORA, bright * [0.30, 0.62, 1.0][i]);
                strata(
                    f,
                    col,
                    &[
                        (view.row(foot - tall), step(0)),
                        (view.row(foot - tall * 0.56), step(1)),
                        (view.row(foot - tall * 0.20), step(2)),
                        (view.row(foot), INK),
                    ],
                );
            }
        }
    }

    /// The world serpent, rising out of the fjord behind the near hills.
    fn serpent(&mut self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        let t = ctx.time;
        // Something this large moves slowly, so its body is worked out again only
        // twelve times a second.
        let tick = (t * 12.0) as i64;
        let fresh = self.tick != Some((tick, *view));
        self.tick = Some((tick, *view));
        if fresh {
            self.body.clear();
        }
        for (joints, depth) in [
            (
                &[
                    (-92.0, 26.0, 6.4),
                    (-80.0, 5.0, 6.8),
                    (-66.0, -3.0, 7.0),
                    (-52.0, 5.0, 6.6),
                    (-44.0, 26.0, 6.0),
                ][..],
                0.72,
            ),
            (
                &[
                    (74.0, 26.0, 5.6),
                    (80.0, 8.0, 6.0),
                    (92.0, 1.0, 6.2),
                    (108.0, 10.0, 6.0),
                ][..],
                0.72,
            ),
        ]
        .into_iter()
        .filter(|_| fresh)
        {
            let coil = Coil::new(joints, t);
            let body = |p: Point| finned(coil.place(p));
            self.body.add(view, coil.area(), body, |p| {
                tone(SCALES, scales(coil.place(p), depth))
            });
        }
        // The head hangs over the travellers and breathes.
        let look = ctx.mouse.map_or(0.0, |at| {
            ((view.cell(at).1 + 12.0) / 30.0).clamp(-1.0, 1.0) * 2.4
        });
        self.gaze = ease(self.gaze, look, 1.6, ctx.dt);
        let nod = ((t * 0.37).sin() * 1.3, (t * 0.29).sin() * 1.1 + self.gaze);
        let (hx, hy) = (48.0 + nod.0, -9.0 + nod.1);
        let neck = Coil::new(
            &[
                (hx - 4.0, hy, 5.2),
                (hx + 6.0, hy - 0.6, 6.4),
                (hx + 15.0, hy + 6.0, 7.4),
                (hx + 17.0 - nod.0, 12.0, 8.0),
                (hx + 11.0 - nod.0, 28.0, 8.4),
            ],
            t,
        );
        let body = |p: Point| finned(neck.place(p));
        if fresh {
            self.body.add(view, neck.area(), body, |p| {
                tone(SCALES, scales(neck.place(p), 1.0))
            });
        }
        self.body.lay(f);
        let call = (self.flare * 1.4 - 0.25).max(ctx.audio.bass * 0.9 - 0.25);
        self.jaw = ease(self.jaw, call.clamp(0.0, 1.0), 7.0, ctx.dt);
        let gape = self.jaw * 5.0;
        let local = |p: Point| (p.0 - hx, p.1 - hy);
        const SKULL: [Point; 12] = [
            (4.0, -5.4),
            (-1.0, -7.4),
            (-6.0, -7.2),
            (-9.0, -5.4),
            (-14.0, -3.6),
            (-19.0, -1.6),
            (-21.6, 0.8),
            (-21.0, 2.6),
            (-15.0, 2.2),
            (-9.0, 2.6),
            (-3.0, 3.4),
            (4.0, 4.8),
        ];
        let skull = |p: Point| {
            let q = local(p);
            // Horns sweep back from the brow.
            let horns =
                segment(q, (-3.0, -6.4), (6.0, -12.6)).min(segment(q, (1.0, -5.4), (10.0, -9.4)))
                    - (0.95 - (q.0 * 0.06)).clamp(0.25, 1.1);
            polygon(q, &SKULL).min(horns)
        };
        let jaw = |p: Point| {
            let q = local(p);
            let drop = (1.0 - q.0) / 20.0 * gape;
            let chin = polygon(
                (q.0, q.1 - drop.max(0.0)),
                &[
                    (4.0, 2.6),
                    (-8.0, 3.4),
                    (-19.0, 3.2),
                    (-19.6, 4.4),
                    (-12.0, 6.6),
                    (-3.0, 7.6),
                    (5.0, 6.4),
                ],
            );
            // A beard of spines under it.
            let spines = [-14.0, -9.5, -5.0]
                .map(|x| segment((q.0, q.1 - drop.max(0.0)), (x, 5.4), (x + 3.4, 9.6)) - 0.62)
                .into_iter()
                .fold(f32::MAX, f32::min);
            chin.min(spines) * 0.8
        };
        let area = (hx - 26.0, hy - 16.0, hx + 14.0, hy + 17.0);
        if gape > 0.5 {
            // Cold light from deep inside.
            let throat = |p: Point| {
                let q = local(p);
                let drop = ((1.0 - q.0) / 20.0 * gape).max(0.0);
                ((q.1 - 1.8 - drop * 0.5).abs() - drop * 0.5 - 1.0)
                    .max(-17.0 - q.0)
                    .max(q.0)
            };
            stamp(f, view, area, |p| throat(p) * 0.7, |_| tone(RUNE, 0.35));
        }
        stamp(f, view, area, jaw, |p| {
            tone(SCALES, if local(p).1 > 5.6 { 0.26 } else { 0.46 })
        });
        stamp(f, view, area, skull, |p| {
            let (x, y) = local(p);
            let top = -7.2 + (x + 3.5).abs() * 0.22;
            tone(
                SCALES,
                if y < top + 1.5 {
                    0.95
                } else if y > 0.9 {
                    0.72
                } else if (x * 0.34 + y * 0.5).sin() > 0.5 {
                    0.30
                } else {
                    0.50
                },
            )
        });
        // The line of the mouth, a nostril, and an eye that blinks now and then.
        let line = |p: Point| {
            let q = local(p);
            let lip = segment(q, (-20.0, 2.7), (-3.0, 3.7)) - 0.40;
            lip.min(disc(q, (-18.4, 0.0), 0.62))
        };
        stamp(f, view, area, line, |_| tone(SCALES, 0.0));
        let socket = |p: Point| {
            let q = local(p);
            ((q.0 + 8.4) / 2.9).hypot((q.1 + 2.5) / 1.75) * 1.75 - 1.75
        };
        stamp(f, view, area, socket, |_| tone(SCALES, 0.0));
        if (t / 6.3).fract() > 0.03 {
            let wide = 1.25 + self.jaw * 0.3;
            let iris = |p: Point| {
                let q = local(p);
                ((q.0 + 8.6) / 2.0).hypot((q.1 + 2.4) / wide) * wide - wide
            };
            let burn = 0.80 + (t * 0.9).sin() * 0.08 + self.flare * 0.2;
            stamp(f, view, area, iris, |_| {
                tone(EYE, (burn * 12.0).round() / 12.0)
            });
        }
    }

    fn weather(&mut self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        let lean = ctx.mouse.map_or(0.35, |at| view.cell(at).0 / 32.0);
        self.wind = ease(self.wind, lean + (ctx.time * 0.5).sin() * 0.3, 1.5, ctx.dt);
        self.blown += self.wind * ctx.dt * 13.0;
        let (w, h) = (f.w as f32, f.h as f32);
        for i in 0..(f.w * f.h / 78).clamp(20, 190) {
            let key = hash(i as u32 * 7 + 3);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let near = unit(0);
            let y = (unit(8) + ctx.time * (0.050 + near * 0.085)).fract() * h;
            let flutter = (ctx.time * (0.7 + unit(16)) + unit(24) * 6.0).sin() * 1.6;
            let x = unit(16) * w * 1.3 + self.blown * (0.5 + near) * view.unit + flutter;
            let glyph = if near > 0.72 { '•' } else { '·' };
            let at = (x.rem_euclid(w) as i32, y as i32);
            // A flake is gone once it lands.
            let (x, y) = view.cell(at);
            if y < field(x) {
                f.over(at.0, at.1, glyph, tone(SNOW, 0.96));
            }
        }
    }
}

impl Piece for Leviathan {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.fly(ctx, &view);
        if self.picture.show(f, &view, land) {
            self.picture.front(&view, |p| p.1 > far_ridge(p.0));
            self.hills = Picture::mark(&view, |p| {
                p.1 > near_ridge(p.0) || pine(p) || p.1 > field(p.0) || travellers(p).is_some()
            });
        }
        self.sky(f, &view, ctx);
        // The mountains stand in front of the lights.
        self.picture.cover(f);
        self.serpent(f, &view, ctx);
        self.picture.restore(f, &self.hills);
        self.axe(f, &view, ctx);
        if let Some((at, age)) = self.frost {
            // Shards of ice jump outward and hang for a moment.
            let open = 1.0 - (1.0 - age / 0.9).powi(3);
            for i in 0..14 {
                let key = hash(i * 13 + 5);
                let angle = i as f32 * 0.449 + (key % 10) as f32 * 0.03;
                let far = (9.0 + (key % 7) as f32) * open;
                let (s, c) = angle.sin_cos();
                let (tip, tail) = (
                    (at.0 + c * far, at.1 + s * far),
                    (at.0 + c * far * 0.55, at.1 + s * far * 0.55),
                );
                let width = 0.9 * (1.0 - age / 0.9);
                let area = (at.0 - 18.0, at.1 - 18.0, at.0 + 18.0, at.1 + 18.0);
                let shard = |p: Point| segment(p, tail, tip) - width;
                stamp(f, &view, area, shard, |_| tone(RUNE, 1.0 - age * 0.5));
            }
        }
        self.weather(f, &view, ctx);
    }
}
