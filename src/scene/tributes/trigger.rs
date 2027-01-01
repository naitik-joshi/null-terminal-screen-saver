//! For Devil May Cry. Somebody in a long coat waits above a gothic town under a
//! red moon. Cut the air with the pointer and the night starts keeping score.

use crate::{
    canvas::{
        Picture, Point, Rgb, Stencil, View, blend, cloud, disc, hex, polygon, reveal, segment,
        slab, smooth, spline, stamp,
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
        ],
    )
}

const MOON: Point = (-10.0, -7.0);
const PERCH: Point = (-9.0, 14.0);
/// How large he is drawn.
const GROWN: f32 = 1.22;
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
            (false, false) => hex(0xe2503e),
            (false, true) => hex(0xb8332f),
            (true, false) => hex(0xffe1c8),
            (true, true) => hex(0xffb08a),
        };
    } else if moon < 5.0 {
        color = blend(color, hex(0xe2503e), if burning { 0.34 } else { 0.20 });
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
    let black = hex(if burning { 0x12040c } else { 0x080305 });
    let mut solid = y > 27.0 + (x * 0.11).sin() * 0.8;
    // Spires: each a tower, a needle, and small pinnacles at its shoulders.
    for (at, wide, top, tip) in [
        (-58.0, 7.0, 4.0, -18.0),
        (-40.0, 4.6, 12.0, -3.0),
        (-9.0, 8.4, 20.0, 14.8),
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
    // Rooftops, and flying buttresses between the spires.
    let roof = 23.0 - ((x + 3.0) * 0.14).sin().abs() * 5.0;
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

    fn hunter(&self, f: &mut Frame, view: &View, t: f32) {
        let (px, py) = PERCH;
        let gust = (t * 1.3).sin() * 0.6 + (t * 2.9).sin() * 0.3;
        let wind = |k: f32| (t * 3.1 - k).sin() * (0.5 + k * 0.45) + gust * k * 0.4;
        // The coat streams away to the right in three tails.
        let coat = spline(
            &[
                (-2.9, -14.6),
                (-0.4, -16.0),
                (2.6, -14.4),
                (3.4, -8.0),
                (7.0 + wind(1.0), -4.4 + wind(1.6) * 0.5),
                (13.6 + wind(2.0), -2.6 + wind(2.6) * 0.8),
                (8.6 + wind(1.5), -0.6 + wind(2.2) * 0.5),
                (10.4 + wind(2.3), 2.4 + wind(3.0) * 0.5),
                (4.0 + wind(0.8) * 0.5, -0.4),
                (1.2, -2.0),
                (-2.6, -3.6),
                (-3.4, -9.0),
            ],
            4,
        );
        let figure = |p: Point| {
            let q = ((p.0 - px) / GROWN, (p.1 - py) / GROWN);
            let head = disc(q, (-0.5, -18.0), 1.75);
            let hair = polygon(
                q,
                &[
                    (-2.4, -18.6),
                    (-0.6, -20.8),
                    (1.9, -19.4),
                    (2.5, -16.4),
                    (0.6, -16.2),
                    (-1.0, -18.0),
                ],
            );
            let legs =
                segment(q, (-1.4, -5.0), (-2.6, 1.0)).min(segment(q, (0.6, -5.0), (1.6, 1.0)))
                    - 1.15;
            let arm = segment(q, (-2.4, -13.6), (-5.0, -9.6)).min(segment(
                q,
                (-5.0, -9.6),
                (-3.6, -14.4),
            )) - 0.85;
            head.min(hair).min(legs).min(arm).min(polygon(q, &coat))
        };
        // A broad sword rests across his shoulder.
        let sword = |p: Point| {
            let q = ((p.0 - px) / GROWN, (p.1 - py) / GROWN);
            let blade = polygon(
                q,
                &[
                    (-3.4, -16.6),
                    (-2.2, -14.6),
                    (13.6, -26.0),
                    (15.4, -28.8),
                    (12.0, -28.2),
                ],
            );
            let guard = segment(q, (-4.9, -17.2), (-1.3, -12.4)) - 0.62;
            let grip = segment(q, (-3.2, -14.9), (-7.2, -12.0)) - 0.55;
            blade.min(guard).min(grip)
        };
        let area = (px - 11.0, py - 37.0, px + 27.0, py + 7.0);
        let aura = self
            .devil
            .map_or(0.0, |age| (age * 6.0).min(1.0) * smooth(4.2, 3.4, age));
        if aura > 0.0 {
            // What was inside opens its wings.
            let beat = (t * 2.3).sin() * 1.8;
            let wing = |p: Point| {
                let q = ((p.0 - px).abs(), p.1 - py);
                let spread = aura * 1.0;
                polygon(
                    q,
                    &[
                        (1.0, -15.0),
                        (12.0 * spread, -27.0 + beat),
                        (30.0 * spread, -31.0 - beat),
                        (25.0 * spread, -21.0),
                        (27.0 * spread, -12.0 + beat),
                        (18.5 * spread, -14.6),
                        (16.0 * spread, -5.6),
                        (9.0 * spread, -10.0),
                        (2.0, -6.0),
                    ],
                )
            };
            let wide = (px - 34.0, py - 36.0, px + 34.0, py + 2.0);
            stamp(f, view, wide, |p| wing(p) - 0.9, |_| tone(DEVIL, 1.0));
            stamp(f, view, wide, wing, |_| tone(DEVIL, 0.10));
            stamp(
                f,
                view,
                area,
                |p| figure(p).min(sword(p)) - 0.9,
                |_| tone(DEVIL, 1.0),
            );
        }
        stamp(f, view, area, figure, |p| {
            let (x, y) = ((p.0 - px) / GROWN, (p.1 - py) / GROWN);
            if y < -16.2 {
                tone(STEEL, if aura > 0.0 { 0.9 } else { 0.66 })
            } else if x > 3.0 || y < -4.0 {
                tone(NIGHT, 0.34)
            } else {
                tone(NIGHT, 0.0)
            }
        });
        stamp(f, view, area, sword, |p| {
            tone(STEEL, if p.0 - px < -1.0 { 0.20 } else { 0.58 })
        });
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
            let heart = (PERCH.0, PERCH.1 - 12.0);
            let wide = if age < 3.4 {
                age * 260.0
            } else {
                (4.2 - age) * 170.0
            };
            reveal(f, &view, &self.burning, |p| disc(p, heart, wide) < 0.0);
        }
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
                        -44.0 + t * (PERCH.1 + 28.0),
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
