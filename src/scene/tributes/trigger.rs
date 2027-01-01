//! For Devil May Cry. Somebody in a long red coat waits above a gothic town under
//! a pale moon. Cut the air with the pointer and the night starts keeping score.

use crate::{
    canvas::{
        Decal, Picture, Point, Rgb, Stencil, View, blend, cloud, disc, hex, polygon, ramp, reveal,
        segment, slab, smooth, spline, stamp,
    },
    identity::Letter,
    scene::hash,
    terminal::Frame,
    theme::{Scheme, tone},
};

use super::{Piece, SceneFrame};

const FIRE: usize = 0;
const STEEL: usize = 1;
const NIGHT: usize = 2;
const GOLD: usize = 3;
const DEVIL: usize = 4;
const COAT: usize = 7;
const BONE: usize = 8;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x0b0407,
        [0xff6a4c, 0xe8b25a, 0xff3d3a, 0xa8747c, 0xffeadc],
        &[
            (0x1c0509, 0xff4136),
            (0x1a1418, 0xffffff),
            (0x060204, 0x3c1420),
            (0x2a1206, 0xffcb5c),
            (0x12061c, 0xb45cff),
            (0x0b0407, 0x7c1420),
            (0x7c1420, 0xffb08a),
            (0x200406, 0xf03a2e),
            (0x4a1c20, 0xfff2e2),
        ],
    )
}

const MOON: Point = (-10.0, -7.0);
const PERCH: Point = (-9.0, 17.4);
/// How large he is drawn.
const GROWN: f32 = 1.72;
const RANKS: [&str; 7] = ["D", "C", "B", "A", "S", "SS", "SSS"];

struct Slash {
    from: Point,
    to: Point,
    bow: f32,
    age: f32,
}

pub struct Trigger {
    calm: Picture,
    burning: Picture,
    slashes: Vec<Slash>,
    last: Option<Point>,
    style: f32,
    shown: usize,
    letters: Option<((usize, View), [Stencil; 2])>,
    stamped: f32,
    devil: Option<f32>,
    idle: f32,
    count: u32,
    figure: Option<((View, bool), Decal)>,
}

fn town(p: Point, burning: bool) -> Rgb {
    let (x, y) = p;
    let mut color = if burning {
        blend(hex(0x3a0a24), hex(0xc42a2c), smooth(-40.0, 34.0, y))
    } else {
        blend(hex(0x0b0407), hex(0x5c101a), smooth(-36.0, 30.0, y))
    };
    let moon = disc(p, MOON, 25.0);
    if moon < 0.0 {
        let seas = cloud(x * 0.075 + 4.0, y * 0.075, 3);
        color = match (burning, seas > 0.56) {
            (false, false) => ramp(0x4a1c20, 0xfff2e2, 0.90),
            (false, true) => ramp(0x4a1c20, 0xfff2e2, 0.72),
            (true, false) => hex(0xffe1c8),
            (true, true) => hex(0xffb08a),
        };
    } else if moon < 5.0 {
        color = blend(color, hex(0xe2503e), if burning { 0.34 } else { 0.30 });
    }
    // Thin clouds drawn straight across the moon.
    for (level, from, to) in [
        (-15.0, -60.0, 4.0),
        (-1.0, -14.0, 46.0),
        (4.5, -52.0, -12.0),
    ] {
        let taper = smooth(from, from + 20.0, x) * smooth(to, to - 20.0, x);
        if (y - level - (x * 0.09).sin() * 0.8).abs() < taper * 1.15 {
            color = hex(if burning { 0xc42a2c } else { 0x4a0e18 });
        }
    }
    let black = hex(0x080305);
    let mut solid = y > 27.0 + (x * 0.11).sin() * 0.8;
    // Spires: each a tower, a needle, and small pinnacles at its shoulders.
    for (at, wide, top, tip) in [
        (-58.0, 7.0, 4.0, -18.0),
        (-40.0, 4.6, 12.0, -3.0),
        (-9.0, 10.0, 21.0, 20.9),
        (20.0, 4.4, 12.0, -4.0),
        (36.0, 6.0, 7.0, -14.0),
        (56.0, 8.0, 16.0, 2.0),
        (72.0, 5.0, 9.0, -8.0),
    ] {
        let dx = (x - at).abs();
        solid |= dx < wide && y > top;
        let rise = (top - y) / (top - tip);
        solid |= (0.0..1.0).contains(&rise) && dx < wide * 0.80 * (1.0 - rise).powf(1.25);
        let side = (dx - wide + 0.4).abs();
        solid |= side < 0.9 * ((y - top + 6.0) / 6.0).clamp(0.0, 1.0) && y > top - 6.0;
        if tip < 0.0 {
            // A cross on the tallest of them.
            solid |= dx < 0.42 && y > tip - 4.4 && y < tip + 1.0;
            solid |= dx < 1.7 && (y - tip + 2.9).abs() < 0.42;
        }
    }
    // The ledge he stands on, held up by steps of stone.
    let (lx, ly) = ((x + 9.0).abs(), y - 19.2);
    solid |= lx < 14.0 && (0.0..1.5).contains(&ly);
    solid |= lx < 12.4 && (2.1..3.4).contains(&ly);
    solid |= lx < 11.0 && ly > 1.0;
    // Rooftops, and flying buttresses between the spires.
    let roof = 24.0 - ((x + 3.0) * 0.14).sin().abs() * 5.0;
    solid |= y > roof;
    if solid {
        color = black;
        // Lancet windows with candles behind them.
        for (at, foot, tall) in [
            (-60.4, 20.0, 9.0),
            (-55.6, 20.0, 9.0),
            (-40.0, 24.0, 7.0),
            (36.0, 21.0, 9.0),
            (20.0, 24.0, 6.0),
            (53.0, 27.0, 6.0),
            (59.0, 27.0, 6.0),
            (72.0, 22.0, 7.0),
        ] {
            let q = (x - at, y - foot);
            let arch = disc((q.0, (q.1 + tall - 1.4).min(0.0) * 0.62), (0.0, 0.0), 1.25);
            if arch < 0.0 && q.1 < 0.0 && q.1 > -tall - 1.0 {
                color = hex(if q.0.abs() < 0.26 { 0x2a1206 } else { 0xe09a44 });
            }
        }
        // And one rose window under the ledge.
        let rose = (x + 9.0, y - 30.0);
        let r = rose.0.hypot(rose.1);
        if r < 5.6 {
            let petal = (rose.1.atan2(rose.0) * 4.0).cos().abs();
            color = hex(if r < 1.4 || (petal > 0.34 && r > 2.0 && r < 5.0) {
                0xff4136
            } else {
                0x1c0509
            });
        }
    }
    color
}

impl Trigger {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            calm: Picture::flat(scheme),
            burning: Picture::flat(scheme),
            slashes: Vec::new(),
            last: None,
            style: 0.9,
            shown: 0,
            letters: None,
            stamped: 1.0,
            devil: None,
            idle: 0.0,
            count: 0,
            figure: None,
        }
    }

    fn cut(&mut self, from: Point, to: Point) {
        self.count += 1;
        let side = if self.count % 2 == 0 { 1.0 } else { -1.0 };
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        self.slashes.truncate(9);
        self.slashes.insert(
            0,
            Slash {
                from,
                to,
                bow: side * length * 0.13,
                age: 0.0,
            },
        );
    }

    fn play(&mut self, ctx: &SceneFrame<'_>, view: &View) {
        let pointer = ctx.mouse.map(|at| view.cell(at));
        if let (Some(a), Some(b)) = (self.last, pointer) {
            // Only a real swing counts, not a pointer being put down somewhere.
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            if length > 5.0 {
                let reach = 1.5;
                let far = (b.0 + (b.0 - a.0) * reach, b.1 + (b.1 - a.1) * reach);
                let back = (a.0 - (b.0 - a.0) * reach, a.1 - (b.1 - a.1) * reach);
                self.cut(back, far);
                self.style += 0.05 + length * 0.006;
                self.last = pointer;
                self.idle = 0.0;
            }
        } else {
            self.last = pointer;
        }
        if pointer.is_none() {
            self.last = None;
        }
        // Left alone, he practises.
        self.idle += ctx.dt * (1.0 + ctx.audio.energy * 2.2);
        if self.idle > 1.7 {
            self.idle = 0.0;
            let key = hash(self.count * 77 + 5);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let angle = unit(0) * std::f32::consts::TAU;
            let (s, c) = angle.sin_cos();
            let far = 17.0 + unit(8) * 11.0;
            let at = (
                PERCH.0 + (unit(16) - 0.5) * 16.0,
                PERCH.1 - 16.0 + (unit(24) - 0.5) * 12.0,
            );
            self.cut(
                (at.0 - c * far, at.1 - s * far * 0.6),
                (at.0 + c * far, at.1 + s * far * 0.6),
            );
            self.style += 0.42;
        }
        self.style += ctx.audio.beat * ctx.dt * 2.2;
        if ctx.click.is_some() {
            self.devil = Some(0.0);
            self.style += 1.0;
        }
        self.devil = self.devil.map(|age| age + ctx.dt).filter(|age| *age < 4.2);
        // The higher the rank, the faster it slips away.
        let drain = 0.16 + self.style * 0.055;
        self.style = (self.style - drain * ctx.dt).clamp(0.0, 6.99);
        let rank = self.style as usize;
        self.stamped += ctx.dt;
        if rank != self.shown {
            if rank > self.shown {
                self.stamped = 0.0;
            }
            self.shown = rank;
        }
        for slash in &mut self.slashes {
            slash.age += ctx.dt;
        }
        self.slashes.retain(|slash| slash.age < 0.42);
    }

    fn hunter(&mut self, f: &mut Frame, view: &View, t: f32) {
        let (px, py) = PERCH;
        let gust = (t * 1.3).sin() * 0.6 + (t * 2.9).sin() * 0.3;
        let wind = |k: f32| (t * 3.1 - k).sin() * (0.35 + k * 0.28) + gust * k * 0.3;
        let local = |p: Point| ((p.0 - px) / GROWN, (p.1 - py) / GROWN);
        let area = (
            px - 12.0 * GROWN,
            py - 32.0 * GROWN,
            px + 18.0 * GROWN,
            py + 2.0 * GROWN,
        );
        // The coat behind his legs streams away to the right in torn tails.
        let tails = spline(
            &[
                (-3.4, -9.6),
                (3.2, -9.6),
                (6.6 + wind(1.0) * 0.5, -7.4),
                (14.6 + wind(2.4), -7.2 + wind(2.9) * 0.6),
                (10.6 + wind(1.8) * 0.6, -4.2 + wind(2.2) * 0.4),
                (14.8 + wind(2.8), -1.6 + wind(3.3) * 0.5),
                (8.2 + wind(1.6) * 0.5, -1.4),
                (7.6 + wind(2.0) * 0.5, 1.0),
                (0.6, -2.2),
                (-3.8, -0.4 + wind(1.2) * 0.3),
                (-5.0 + wind(1.4) * 0.3, -1.4),
            ],
            4,
        );
        // A broad sword rests across his shoulder, behind his head.
        let (hilt, aim) = ((-4.4, -15.4), (0.795_f32, -0.606_f32));
        let along = |q: Point| {
            let d = (q.0 - hilt.0, q.1 - hilt.1);
            (d.0 * aim.0 + d.1 * aim.1, d.0 * -aim.1 + d.1 * aim.0)
        };
        let blade = |p: Point| {
            let (far, side) = along(local(p));
            let point = ((25.0 - far) / 4.6).clamp(0.0, 1.0);
            (side.abs() - 1.45 * point.sqrt()).max(-far).max(far - 25.0) * 0.9
        };
        let guard = |p: Point| {
            let q = along(local(p));
            let cross = polygon(
                q,
                &[
                    (-0.5, -3.3),
                    (1.5, -3.7),
                    (0.9, -1.2),
                    (1.6, 0.0),
                    (0.9, 1.2),
                    (1.5, 3.7),
                    (-0.5, 3.3),
                    (-0.9, 0.0),
                ],
            );
            let grip = segment(q, (-5.4, 0.0), (-0.4, 0.0)) - 0.55;
            cross.min(grip).min(disc(q, (-5.8, 0.0), 0.95))
        };
        let legs = |p: Point| {
            let q = local(p);
            let bones = [
                ((-1.3, -8.0), (-2.5, -3.6)),
                ((-2.5, -3.6), (-3.1, 0.2)),
                ((1.3, -8.0), (2.3, -3.6)),
                ((2.3, -3.6), (3.3, 0.2)),
            ];
            let near = bones.map(|(a, b)| segment(q, a, b));
            let soles =
                slab(q, (-3.5, 0.7), (1.5, 0.5), 0.2).min(slab(q, (3.8, 0.7), (1.5, 0.5), 0.2));
            (near.into_iter().fold(f32::MAX, f32::min) - 1.2).min(soles)
        };
        let chest = |p: Point| {
            polygon(
                local(p),
                &[(-2.3, -14.8), (2.3, -14.8), (2.3, -7.0), (-2.3, -7.0)],
            )
        };
        let coat = [
            // Shoulders and the two front edges, left and right.
            vec![
                (-1.0, -15.4),
                (-4.2, -14.8),
                (-4.0, -9.4),
                (-5.4, -2.6),
                (-3.0, -2.0),
                (-1.9, -8.6),
                (-1.4, -12.6),
            ],
            vec![
                (1.0, -15.4),
                (4.2, -14.8),
                (4.0, -9.4),
                (7.0, -3.2),
                (4.2, -2.2),
                (2.1, -8.6),
                (1.4, -12.6),
            ],
            // A collar turned up against the wind.
            vec![(-3.0, -14.6), (-3.1, -17.2), (-1.2, -15.6), (-0.9, -14.2)],
            vec![(3.0, -14.6), (3.3, -17.4), (1.2, -15.6), (0.9, -14.2)],
        ];
        let body = |p: Point| {
            let q = local(p);
            let cloth = coat.iter().map(|part| polygon(q, part));
            cloth.fold(f32::MAX, f32::min)
        };
        let sleeves = |p: Point| {
            let q = local(p);
            let bones = [
                ((-3.9, -14.0), (-7.0, -11.0)),
                ((-7.0, -11.0), (-6.4, -13.2)),
                ((3.9, -14.0), (5.7, -11.0)),
                ((5.7, -11.0), (6.0, -8.2)),
            ];
            let near = bones.map(|(a, b)| segment(q, a, b));
            near.into_iter().fold(f32::MAX, f32::min) - 1.15
        };
        let gloves = |p: Point| {
            let q = local(p);
            disc(q, (-6.5, -13.7), 1.0).min(disc(q, (6.1, -7.2), 0.95))
        };
        let pistol = |p: Point| {
            let q = local(p);
            let barrel = segment(q, (6.3, -6.9), (7.5, -2.9)) - 0.55;
            barrel.min(segment(q, (6.1, -7.2), (7.1, -7.6)) - 0.45)
        };
        let face = |p: Point| {
            let q = local(p);
            let head = (q.0 / 1.55).hypot((q.1 + 17.7) / 2.0) * 1.55 - 1.55;
            head.min(slab(q, (0.0, -15.4), (0.8, 0.8), 0.0))
        };
        let hair = |p: Point| {
            polygon(
                local(p),
                &[
                    (-2.5, -15.6),
                    (-2.7, -18.6),
                    (-1.6, -20.6),
                    (0.5, -21.2),
                    (2.3, -20.0),
                    (2.9 + gust * 0.3, -17.4),
                    (3.3 + gust * 0.5, -15.8),
                    (1.9, -16.4),
                    (1.5, -18.2),
                    (0.5, -19.0),
                    (-0.9, -17.9),
                    (-1.5, -17.2),
                ],
            )
        };
        let aura = self
            .devil
            .map_or(0.0, |age| (age * 6.0).min(1.0) * smooth(4.2, 3.4, age));
        if aura > 0.0 {
            // What was inside opens its wings.
            let beat = (t * 2.3).sin() * 1.3;
            let wing = |p: Point| {
                let q = local(p);
                let q = (q.0.abs(), q.1);
                let wide = aura;
                polygon(
                    q,
                    &[
                        (1.0, -13.0),
                        (10.0 * wide, -22.0 + beat),
                        (26.0 * wide, -26.0 - beat),
                        (21.6 * wide, -18.0),
                        (24.0 * wide, -10.0 + beat),
                        (16.0 * wide, -12.4),
                        (14.0 * wide, -4.6),
                        (8.0 * wide, -8.6),
                        (2.0, -5.0),
                    ],
                )
            };
            let wide = (px - 28.0 * GROWN, py - 29.0 * GROWN, px + 28.0 * GROWN, py);
            stamp(f, view, wide, |p| wing(p) - 0.6, |_| tone(DEVIL, 1.0));
            stamp(f, view, wide, wing, |p| {
                // Bones fan out through the skin of each wing.
                let q = local(p);
                let bone = [(26.0, -26.0), (24.0, -10.0), (14.0, -4.6)]
                    .map(|tip| segment((q.0.abs(), q.1), (1.5, -12.0), tip))
                    .into_iter()
                    .fold(f32::MAX, f32::min);
                tone(DEVIL, if bone < 0.5 { 0.55 } else { 0.10 })
            });
            let outline = |p: Point| {
                let q = polygon(local(p), &tails);
                let parts = [q, blade(p), legs(p), body(p), sleeves(p), hair(p)];
                parts.into_iter().fold(f32::MAX, f32::min) - 0.5
            };
            stamp(f, view, area, outline, |_| tone(DEVIL, 1.0));
        }
        let lit = if aura > 0.0 { 0.12 } else { 0.0 };
        // Only the cloth and the hair move, so the rest of him is kept.
        let part = |l: f32, t: f32, r: f32, b: f32| {
            (
                px + l * GROWN,
                py + t * GROWN,
                px + r * GROWN,
                py + b * GROWN,
            )
        };
        let cloth = part(-7.0, -11.0, 19.0, 3.0);
        stamp(
            f,
            view,
            cloth,
            |p| polygon(local(p), &tails),
            |p| {
                let q = local(p);
                // Long folds follow the wind.
                let fold = (q.1 * 1.5 - q.0 * 0.42 - t * 1.1).sin() > 0.35;
                tone(COAT, if fold { 0.52 } else { 0.28 } + lit)
            },
        );
        let key = (*view, aura > 0.0);
        let kept = self.figure.take().filter(|(seen, _)| *seen == key);
        let figure = kept.map(|(_, figure)| figure).unwrap_or_else(|| {
            let mut figure = Decal::default();
            figure.add(view, part(-5.0, -32.0, 17.0, -13.0), blade, |p| {
                let (far, side) = along(local(p));
                tone(
                    STEEL,
                    if side < -0.7 {
                        1.0
                    } else if side.abs() < 0.42 && far < 19.0 {
                        0.22
                    } else {
                        0.62
                    },
                )
            });
            figure.add(view, part(-11.0, -20.0, -1.0, -9.0), guard, |p| {
                let (far, side) = along(local(p));
                if side.abs() < 1.0 && far > -0.7 {
                    tone(BONE, 0.95)
                } else {
                    tone(STEEL, if far < -0.7 { 0.14 } else { 0.42 })
                }
            });
            figure.add(view, part(-6.0, -10.0, 6.0, 2.0), legs, |p| {
                let q = local(p);
                tone(
                    NIGHT,
                    if q.1 > -3.2 {
                        0.04
                    } else if q.0 < -1.6 || (0.8..2.0).contains(&q.0) {
                        0.72
                    } else {
                        0.40
                    },
                )
            });
            figure.add(view, part(-3.0, -16.0, 3.0, -6.0), chest, |p| {
                let q = local(p);
                if q.1 > -8.4 {
                    if q.0.abs() < 0.8 {
                        tone(GOLD, 0.95)
                    } else {
                        tone(NIGHT, 0.05)
                    }
                } else if (q.0 * 1.3 - (q.1 + 11.5)).abs() < 0.8 {
                    tone(STEEL, 0.34)
                } else {
                    tone(NIGHT, 0.46)
                }
            });
            figure.add(view, part(-7.0, -18.0, 9.0, -1.0), body, |p| {
                let q = local(p);
                let edge = (q.0 + 1.6).abs() < 0.45 || (q.0 - 1.7).abs() < 0.45;
                let light = if q.1 < -14.6 {
                    0.92
                } else if edge && q.1 < -8.0 {
                    1.0
                } else if q.0 < -3.2 {
                    0.86
                } else if q.0 < 0.0 {
                    0.66
                } else {
                    0.48
                };
                tone(COAT, light + lit)
            });
            figure.add(view, part(-9.0, -16.0, 8.0, -6.0), sleeves, |p| {
                let q = local(p);
                tone(
                    COAT,
                    if q.0 < 0.0 {
                        0.88
                    } else if q.0 < 5.2 {
                        0.62
                    } else {
                        0.40
                    } + lit,
                )
            });
            figure.add(view, part(4.0, -9.0, 10.0, -1.0), pistol, |_| {
                tone(STEEL, 0.90)
            });
            figure.add(view, part(-9.0, -16.0, 8.0, -5.0), gloves, |_| {
                tone(NIGHT, 0.10)
            });
            figure.add(view, part(-3.0, -21.0, 3.0, -14.0), face, |p| {
                let q = local(p);
                let brow = (q.1 + 17.7).abs() < 0.45 && (q.0.abs() - 0.75).abs() < 0.45;
                if brow {
                    if aura > 0.0 {
                        tone(DEVIL, 1.0)
                    } else {
                        tone(NIGHT, 0.0)
                    }
                } else {
                    tone(BONE, if q.0 < 0.4 { 0.52 } else { 0.34 })
                }
            });
            figure
        });
        figure.lay(f);
        self.figure = Some((key, figure));
        stamp(f, view, part(-4.0, -22.0, 5.0, -14.0), hair, |p| {
            tone(STEEL, if local(p).0 < 0.9 { 0.96 } else { 0.66 })
        });
    }

    /// A few bats cross the moon on their way somewhere.
    fn bats(f: &mut Frame, view: &View, t: f32) {
        for i in 0..5 {
            let seed = i as f32 * 1.9;
            let trip = (t * (0.030 + i as f32 * 0.004) + i as f32 * 0.23).fract();
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let at = (
                MOON.0 + way * (trip - 0.5) * 150.0,
                -24.0 + i as f32 * 5.5 + (t * 1.1 + seed).sin() * 3.0,
            );
            let size = 1.0 + (i % 3) as f32 * 0.28;
            let flap = (t * 9.0 + seed * 2.0).sin() * 1.7;
            let shape = |p: Point| {
                let q = (((p.0 - at.0) / size).abs(), (p.1 - at.1) / size);
                let wing = polygon(
                    q,
                    &[
                        (0.3, -0.5),
                        (2.2, -1.1 - flap * 0.6),
                        (4.7, 0.2 - flap),
                        (3.1, 0.3 - flap * 0.5),
                        (1.9, 0.9 - flap * 0.3),
                        (0.6, 0.8),
                    ],
                );
                wing.min(disc(q, (0.0, 0.0), 0.85))
            };
            let pad = 6.5;
            let area = (at.0 - pad, at.1 - pad, at.0 + pad, at.1 + pad);
            stamp(f, view, area, shape, |_| tone(NIGHT, 0.0));
        }
    }

    fn rank(&mut self, f: &mut Frame, view: &View) {
        let text: Vec<Letter> = RANKS[self.shown].bytes().map(Letter::new).collect();
        let settled = self.stamped > 0.6;
        let pop = 1.0
            + if settled {
                0.0
            } else {
                0.7 * (-self.stamped * 12.0).exp()
            };
        let wide: f32 = text.iter().map(|letter| letter.width() * 0.9).sum();
        // One letter stands tall. Three share the same space.
        let fit = (34.0 / (wide + 0.22)).min(22.0);
        let (size, cx, cy) = (fit * pop, 53.0, -5.0);
        let letter = |p: Point| {
            // Italic, and slightly bigger toward the right.
            let y = (p.1 - cy) / size + 0.5;
            let x = (p.0 - cx) / size + wide * 0.5 - (0.5 - y) * 0.22;
            let mut at = 0.0;
            for letter in &text {
                if letter.holds(x - at, y) {
                    return true;
                }
                at += letter.width() * 0.9;
            }
            false
        };
        let half = (wide * 0.5 + 0.3) * size;
        let area = (cx - half, cy - size * 0.62, cx + half, cy + size * 0.62);
        // A dark twin behind it lifts it off the sky.
        let solid = |dx: f32, dy: f32| {
            move |p: Point| {
                if letter((p.0 - dx, p.1 - dy)) {
                    -0.01
                } else {
                    0.01
                }
            }
        };
        // Once it has landed it only changes with the rank.
        let key = (self.shown, *view);
        let kept = self.letters.take().filter(|(k, _)| settled && *k == key);
        let parts = kept.map_or_else(
            || {
                let shadow = (area.0, area.1, area.2 + 2.0, area.3 + 2.0);
                [
                    Stencil::cut(view, shadow, solid(1.5, 1.5)),
                    Stencil::cut(view, area, solid(0.0, 0.0)),
                ]
            },
            |(_, parts)| parts,
        );
        parts[0].lay(f, view, |_| tone(NIGHT, 0.0));
        let hot = self.shown >= 4;
        parts[1].lay(f, view, |p| {
            let y = (p.1 - cy) / size + 0.5;
            let light = (1.0 - y * 0.55).clamp(0.3, 1.0);
            tone(if hot { GOLD } else { FIRE }, (light * 9.0).round() / 9.0)
        });
        self.letters = settled.then_some((key, parts));
        let (left, right, y) = (cx - 15.0, cx + 15.0, cy + 15.0);
        let filled = left + (right - left) * self.style.fract();
        let bar = (left - 1.0, y - 2.0, right + 1.0, y + 2.0);
        stamp(
            f,
            view,
            bar,
            |p| slab(p, (cx, y), (15.0, 0.9), 0.0),
            |p| {
                tone(
                    if hot { GOLD } else { FIRE },
                    if p.0 < filled { 1.0 } else { 0.16 },
                )
            },
        );
    }
}

impl Piece for Trigger {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.calm.show(f, &view, |p| town(p, false));
        self.burning.prepare(&view, |p| town(p, true));
        self.play(ctx, &view);
        let t = ctx.time;
        if let Some(age) = self.devil {
            // The sky catches from where he stands, and goes out the same way.
            let heart = (PERCH.0, PERCH.1 - 12.0 * GROWN);
            let wide = if age < 3.4 {
                age * 260.0
            } else {
                (4.2 - age) * 170.0
            };
            reveal(f, &view, &self.burning, |p| disc(p, heart, wide) < 0.0);
        }
        Self::bats(f, &view, t);
        self.hunter(f, &view, t);
        if let Some(age) = self.devil.filter(|age| *age < 0.42) {
            for bolt in 0..3_u32 {
                let mut from = (PERCH.0 + (bolt as f32 - 1.0) * 22.0, -44.0);
                for step in 1..=7_u32 {
                    let key = hash(bolt * 57 + step * 13 + (age * 20.0) as u32 * 101);
                    let t = step as f32 / 7.0;
                    let jitter = ((key % 100) as f32 / 50.0 - 1.0) * 8.0 * (1.0 - t);
                    let to = (
                        PERCH.0 + (bolt as f32 - 1.0) * 22.0 * (1.0 - t) + jitter,
                        -44.0 + t * (PERCH.1 + 16.0),
                    );
                    let area = (
                        from.0.min(to.0) - 2.0,
                        from.1 - 2.0,
                        from.0.max(to.0) + 2.0,
                        to.1 + 2.0,
                    );
                    let line = |p: Point| segment(p, from, to) - 0.8 * (1.0 - age / 0.5);
                    stamp(f, &view, area, line, |_| tone(STEEL, 1.0));
                    from = to;
                }
            }
        }
        for slash in &self.slashes {
            // A blade of light: thin at both ends, and it thins as it fades.
            let (a, b) = (slash.from, slash.to);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = dx.hypot(dy).max(1.0);
            let drawn = (slash.age / 0.09).min(1.0);
            let fade = 1.0 - slash.age / 0.42;
            let arc = |p: Point| {
                let (px, py) = (p.0 - a.0, p.1 - a.1);
                let along = (px * dx + py * dy) / (length * length);
                let across = (px * dy - py * dx) / length;
                if !(0.0..drawn).contains(&along) {
                    return 0.01;
                }
                let bend = slash.bow * 4.0 * along * (1.0 - along);
                // The bow makes this steeper than a true distance.
                ((across - bend).abs() - 1.7 * fade * (along * std::f32::consts::PI).sin()) / 1.6
            };
            let pad = slash.bow.abs() + 3.0;
            let area = (
                a.0.min(b.0) - pad,
                a.1.min(b.1) - pad,
                a.0.max(b.0) + pad,
                a.1.max(b.1) + pad,
            );
            let lane = if self.devil.is_some() { DEVIL } else { STEEL };
            stamp(f, &view, area, arc, |_| {
                tone(lane, (0.35 + fade * 0.65).min(1.0))
            });
        }
        self.rank(f, &view);
        // Embers climb past everything, all in one colour.
        for i in 0..(f.w * f.h / 260).clamp(8, 60) {
            let key = hash(i as u32 * 19 + 7);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let rise = (unit(0) + t * (0.05 + unit(8) * 0.07)).fract();
            let x = unit(16) * f.w as f32 + (t * (0.6 + unit(24)) + unit(8) * 6.0).sin() * 3.0;
            let y = (1.0 - rise) * f.h as f32;
            f.over(
                x.rem_euclid(f.w as f32) as i32,
                y as i32,
                '·',
                tone(FIRE, 0.95),
            );
        }
    }
}
