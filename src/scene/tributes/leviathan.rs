//! For God of War. A frost axe stands in the snow under a northern sky. Click
//! anywhere to throw it there, and it comes back to where it stood.

use crate::{
    canvas::{
        Picture, Point, Rgb, Stencil, View, blend, cloud, ease, hex, lerp, polygon, ramp, segment,
        slab, smooth, spline, stamp, strata, turn,
    },
    scene::hash,
    terminal::Frame,
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

const AURORA: usize = 0;
const RUNE: usize = 1;
const SNOW: usize = 2;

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
        ],
    )
}

/// Where the axe stands, as the joint of its head and how far it leans.
const HOME: Point = (-5.0, -15.0);
const LEAN: f32 = -0.20;
const GROUND: f32 = 23.0;
const REACH: f32 = 46.0;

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

fn land(p: Point) -> Rgb {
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
    let near = 15.0 - ridge(x, 47.0, 0.050) * 9.0;
    if y > near {
        color = hex(0x131f2e);
    }
    // A line of pines at the edge of the snow field.
    let tree = (x / 5.2).round();
    let key = hash(tree as i32 as u32 ^ 0xa5);
    let tall = 6.0 + (key % 9) as f32;
    let (tx, foot) = (x - tree * 5.2 - ((key >> 8) % 3) as f32 + 1.0, GROUND + 1.0);
    let up = (foot - y) / tall;
    if x.abs() > 20.0 && (0.0..1.0).contains(&up) {
        let tier = (up * 4.0).fract() * 0.42 + 0.62;
        if tx.abs() < (1.0 - up) * 2.7 * tier + 0.25 {
            color = hex(0x0a121d);
        }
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
        if y - snow < 0.9 {
            color = hex(0xe8f4fb);
        }
    }
    color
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
                    d if d < 2.2 => 1.0,
                    d if d < 4.2 => 0.70,
                    _ if q.1 < -4.4 + q.0 * 0.28 => 0.58,
                    _ => 0.34,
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
        }
        self.sky(f, &view, ctx);
        // The mountains stand in front of the lights.
        self.picture.cover(f);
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
