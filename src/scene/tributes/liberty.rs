//! For Grand Theft Auto IV. A city across the river, late, in the rain. A
//! helicopter follows the pointer, and every click makes it more serious.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, blend, disc, ease, hex, lerp, polygon, ramp, reveal, segment,
        slab, smooth, stamp,
    },
    scene::hash,
    terminal::Frame,
    theme::{Scheme, tone},
};

use super::{Piece, SceneFrame};

const LAMP: usize = 0;
const RED: usize = 4;
const BLUE: usize = 5;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x080b10,
        [0xf2b45c, 0xd8d2c0, 0xe0503c, 0x7f93a8, 0xf4ecd8],
        &[
            (0x120d09, 0xffc266),
            (0x0c121b, 0xa8713c),
            (0x06070a, 0x3a3430),
            (0x0a0f16, 0x8fa3b5),
            (0x14060a, 0xff3b36),
            (0x060a1c, 0x3c78ff),
            (0x1a1712, 0xfff3d2),
            (0x1a2a28, 0x86b8a4),
        ],
    )
}

const SHORE: f32 = 17.0;

/// One building: where it stands, its size, how dark it is, and its crown.
struct Tower {
    left: f32,
    right: f32,
    top: f32,
    near: bool,
    key: u32,
}

fn towers() -> Vec<Tower> {
    let mut all = Vec::new();
    for near in [false, true] {
        let mut x = -150.0_f32;
        let mut i = if near { 900 } else { 0 };
        while x < 150.0 {
            let key = hash(i);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let wide = if near {
                7.0 + unit(0) * 7.0
            } else {
                6.0 + unit(0) * 8.0
            };
            // The skyline gathers into a middle and falls away at the ends.
            let core = (-((x - 4.0) / 27.0_f32).powi(2)).exp();
            let tall = if near {
                5.0 + unit(8) * 13.0 + core * 7.0
            } else {
                11.0 + unit(8) * 15.0 + core * 20.0
            };
            // Open water on the left for the bridge, and on the right for her.
            let clear = x < -44.0 || x + wide > 44.0;
            if !clear && !(near && unit(16) < 0.22) {
                all.push(Tower {
                    left: x,
                    right: x + wide,
                    top: SHORE - tall,
                    near,
                    key,
                });
            }
            x += wide + if near { unit(24) * 2.0 } else { 0.0 };
            i += 1;
        }
    }
    all
}

pub struct Liberty {
    dark: Picture,
    lit: Picture,
    towers: Vec<Tower>,
    craft: Point,
    aim: Point,
    wanted: f32,
    sirens: f32,
    levels: [f32; 10],
}

fn sky(y: f32) -> Rgb {
    // Smog holds the glow of the streets close to the ground.
    let low = smooth(-36.0, SHORE, y);
    ramp(0x0c121b, 0xa8713c, low * low * 0.86)
}

/// The green lady at the mouth of the river, coffee in hand.
fn statue(p: Point) -> Option<Rgb> {
    let p = ((p.0 - 59.0) / 1.25, (p.1 - SHORE) / 1.25 + SHORE);
    let island = slab(p, (0.0, 17.2), (13.0, 1.6), 1.2);
    let plinth = polygon(p, &[(-5.6, 16.5), (-4.2, 9.0), (4.2, 9.0), (5.6, 16.5)]);
    let ledge = slab(p, (0.0, 8.6), (5.0, 0.8), 0.2);
    if island.min(plinth).min(ledge) < 0.0 {
        return Some(hex(if p.0 < -1.5 { 0x3a3430 } else { 0x201e1e }));
    }
    let robe = polygon(
        p,
        &[
            (-4.2, 8.0),
            (-3.0, 1.0),
            (-3.3, -3.6),
            (-1.6, -5.6),
            (1.8, -5.6),
            (3.4, -3.2),
            (3.0, 1.0),
            (4.4, 8.0),
        ],
    );
    let arm = segment(p, (-2.4, -4.4), (-5.2, -11.6)) - 1.05;
    let held = segment(p, (2.6, -3.0), (3.8, 0.6)) - 1.2;
    let neck = segment(p, (0.2, -7.4), (0.2, -5.0)) - 0.95;
    let head = disc((p.0, p.1 * 0.86), (0.2, -7.8), 1.95);
    // Seven points would blur together at this size, so she has five.
    let crown = (-2..=2)
        .map(|i| {
            let (s, c) = (i as f32 * 0.60).sin_cos();
            let at = |r: f32| (0.2 + s * r, -10.0 - c * r);
            segment(p, at(2.0), at(4.6)) - 0.30
        })
        .fold(f32::MAX, f32::min);
    if slab(p, (-5.5, -14.0), (1.5, 2.0), 0.3) < 0.0 {
        return Some(hex(0xffc266));
    }
    (robe.min(arm).min(held).min(neck).min(head).min(crown) < 0.0).then(|| {
        let fold = ((p.0 * 1.5 + p.1 * 0.12).sin() > 0.55) && p.1 > -3.0;
        let band = head < 0.0 && p.1 < -10.2;
        let side = if p.1 < -6.4 { 0.9 } else { -0.6 };
        hex(if p.0 < side && !fold && !band {
            0x86b8a4
        } else {
            0x4a6e62
        })
    })
}

fn city(p: Point, towers: &[Tower], lit: bool) -> Rgb {
    let (x, y) = p;
    if y > SHORE {
        // Black water keeps a dim copy of the sky.
        let deep = smooth(SHORE, 42.0, y);
        let mut color = ramp(0x0c121b, 0xa8713c, 0.60 * (1.0 - deep.powf(0.55)));
        if lit {
            color = blend(color, hex(0xfff3d2), 0.30);
        }
        return color;
    }
    let mut color = sky(y);
    if lit {
        color = blend(color, hex(0xfff3d2), 0.20);
    }
    // A suspension bridge comes in over the water on the left.
    let deck = 6.0 + (x + 40.0) * 0.03;
    if x < -34.0 {
        let span = ((x + 62.0) / 21.0).clamp(-3.0, 1.0);
        let hang = if x < -62.0 {
            lerp(
                deck - 2.0,
                deck - 27.0,
                ((x + 104.0) / 42.0).clamp(0.0, 1.0).powi(2),
            )
        } else {
            lerp(deck - 27.0, deck - 1.0, span.max(0.0).powf(0.72))
        };
        let pier = (x + 62.0).abs();
        let leg = (pier - 3.0).abs() < 0.9 && y > deck - 29.0;
        let brace = pier < 3.0
            && [29.0, 19.0, 9.0]
                .iter()
                .any(|up| (y - deck + up).abs() < 0.9);
        let rope = ((x + 62.0) / 3.0).rem_euclid(1.0) < 0.14 && y > hang && y < deck;
        if leg || brace || (y - deck).abs() < 1.2 || (y - hang).abs() < 0.5 || rope {
            color = hex(0x171618);
        }
    }
    for tower in towers {
        if x < tower.left || x > tower.right {
            continue;
        }
        let middle = (tower.left + tower.right) * 0.5;
        let half = (tower.right - tower.left) * 0.5;
        // Setbacks and spires, so that no two roofs match.
        let crown = match tower.key >> 4 & 7 {
            0 if !tower.near => 7.0 * (1.0 - ((x - middle).abs() / 0.8).min(1.0)),
            1 | 2 => 2.4 * f32::from(u8::from((x - middle).abs() < half * 0.55)),
            3 if !tower.near => (1.0 - (x - middle).abs() / half) * 4.6,
            _ => 0.0,
        };
        if y > tower.top - crown {
            color = match (tower.near, lit) {
                // Distance fades the far row into the haze.
                (false, false) => blend(hex(0x211e1c), hex(0x4f3b2b), smooth(-16.0, SHORE, y)),
                (true, false) => hex(0x121216),
                (false, true) => hex(0x8b7f6c),
                (true, true) => hex(0x57524a),
            };
        }
    }
    if let Some(green) = statue(p) {
        color = if lit {
            blend(green, hex(0xfff3d2), 0.35)
        } else {
            green
        };
    }
    if y > SHORE - 0.9 {
        color = hex(0x07090d);
    }
    color
}

impl Liberty {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            dark: Picture::flat(scheme),
            lit: Picture::flat(scheme),
            towers: towers(),
            craft: (20.0, -28.0),
            aim: (0.0, 24.0),
            wanted: 0.0,
            sirens: 0.0,
            levels: [0.0; 10],
        }
    }

    /// Lit rooms. Every window in a tower shares its wall's two colours, so a
    /// whole floor is one run however many people are awake.
    fn windows(&self, f: &mut Frame, view: &View, time: f32) {
        const ROOMS: [char; 6] = ['▘', '▝', '▖', '▗', '▚', '▞'];
        for (index, tower) in self.towers.iter().enumerate() {
            let (from, to) = (
                view.col(tower.left).ceil() as i32,
                view.col(tower.right) as i32,
            );
            let (top, bottom) = (
                view.row(tower.top).ceil() as i32,
                view.row(SHORE - 0.9) as i32,
            );
            let level = self.levels[index % self.levels.len()];
            let awake = if tower.near { 3 } else { 4 };
            for y in top + 1..bottom {
                // Sound climbs the building floor by floor.
                let height = (bottom - y) as f32 / (bottom - top).max(1) as f32;
                let playing = level > 0.06 && height < level * 1.25;
                let ink = tone(LAMP, if playing { 1.0 } else { 0.74 });
                for x in from + 1..to - 1 {
                    // Buildings in front hide the ones behind.
                    let hidden = !tower.near
                        && self.towers.iter().any(|other| {
                            other.near
                                && x as f32 + 1.0 > view.col(other.left)
                                && (x as f32) < view.col(other.right)
                                && y as f32 + 1.0 > view.row(other.top)
                        });
                    let key = hash(tower.key ^ (x * 131 + y * 7919) as u32);
                    // Now and then somebody gets up or goes to bed.
                    let shift = (time * 0.05 + (key >> 8 & 255) as f32 / 255.0) as u32;
                    let on = hash(key ^ shift) % 10 < if playing { 7 } else { awake };
                    let wall = f.cell(x, y).and_then(|cell| cell.flat());
                    if on && !hidden && wall.is_some() && x < view.w {
                        f.over(x, y, ROOMS[key as usize % ROOMS.len()], ink);
                    }
                }
            }
        }
    }

    /// Light on the water: broken columns under everything that shines.
    fn river(&self, f: &mut Frame, view: &View, ctx: &SceneFrame<'_>) {
        let from = view.row(SHORE).ceil() as i32;
        let phase = ctx.time * 3.4;
        for y in from..f.h {
            let depth = (y - from) as f32 / (f.h - from).max(1) as f32;
            let sway = (y as f32 * 1.9 - ctx.time * 2.2).sin() * (0.5 + depth * 1.8);
            let blue_side = (phase as i32 + y / 2) % 2 == 0;
            let siren = self.sirens * (1.0 - depth * 0.6);
            for x in 0..f.w {
                let source = hash((x as f32 - sway) as i32 as u32 ^ 0x5e1);
                let long = (source >> 8 & 255) as f32 / 255.0;
                let ripple = hash((x * 57 + y * 911) as u32 ^ ((ctx.time * 5.0) as u32 * 17));
                if source % 9 < 2 && depth < long && !ripple.is_multiple_of(4) {
                    let red = siren > 0.05 && source & 64 == 0;
                    let ink = if red {
                        tone(if blue_side { BLUE } else { RED }, 0.35 + siren * 0.65)
                    } else {
                        tone(LAMP, 0.66)
                    };
                    f.over(x, y, '━', ink);
                }
            }
        }
    }

    fn helicopter(&self, f: &mut Frame, view: &View, time: f32) {
        let (x, y) = self.craft;
        let way = if self.aim.0 < x { -1.0 } else { 1.0 };
        let body = |p: Point| {
            let q = ((p.0 - x) * way, p.1 - y);
            let cabin = ((q.0 - 0.6) / 3.4).hypot(q.1 / 1.9) * 1.9 - 1.9;
            let tail = segment(q, (-1.5, -0.4), (-8.6, -1.0)) - 0.5;
            let fin = segment(q, (-8.6, -1.0), (-9.6, -3.2)) - 0.45;
            let skid = segment(q, (-2.2, 2.9), (3.2, 2.9)) - 0.28;
            cabin.min(tail).min(fin).min(skid)
        };
        let area = (x - 12.0, y - 5.0, x + 12.0, y + 5.0);
        stamp(f, view, area, body, |p| {
            tone(2, if p.1 < y - 0.4 { 0.55 } else { 0.10 })
        });
        // The rotor is a blur that flickers between two lengths.
        let wide = if (time * 30.0) as i32 % 2 == 0 {
            8.0
        } else {
            5.0
        };
        let rotor = |p: Point| segment(p, (x - wide, y - 2.9), (x + wide, y - 2.9)) - 0.28;
        stamp(f, view, area, rotor, |_| tone(3, 0.9));
        if (time * 1.6).fract() < 0.28 {
            let lamp = |p: Point| disc(p, (x - way * 9.0, y - 0.6), 0.9);
            stamp(f, view, area, lamp, |_| tone(RED, 1.0));
        }
    }

    /// Cars along the embankment once somebody has been noticed.
    fn chase(&self, f: &mut Frame, view: &View, time: f32) {
        let cars = self.wanted.ceil() as i32;
        for car in 0..cars {
            let pace = 19.0 + (car * 7 % 5) as f32 * 3.0;
            let wide = -view.left() * 2.0 + 20.0;
            let x = (time * pace + car as f32 * 41.0).rem_euclid(wide) - wide * 0.5;
            let flip = (time * 7.0 + car as f32 * 0.5) as i32 % 2 == 0;
            let (a, b) = if flip { (RED, BLUE) } else { (BLUE, RED) };
            let y = SHORE - 1.5;
            for (dx, lane) in [(-1.2, a), (1.2, b)] {
                let light = |p: Point| slab(p, (x + dx, y), (1.1, 0.75), 0.3);
                stamp(f, view, (x - 4.0, y - 2.0, x + 4.0, y + 2.0), light, |_| {
                    tone(lane, 1.0)
                });
            }
        }
    }

    /// Six places in the corner. The last one blinks while the heat is fading.
    fn stars(&self, f: &mut Frame, view: &View, time: f32) {
        let full = self.wanted.ceil() as i32;
        if full == 0 {
            return;
        }
        let outline: [Point; 10] = std::array::from_fn(|i| {
            let (s, c) = (i as f32 * std::f32::consts::PI / 5.0).sin_cos();
            let reach = if i % 2 == 0 { 3.5 } else { 1.5 };
            (s * reach, -c * reach)
        });
        let fading = self.wanted.fract() > 0.0 && self.wanted.fract() < 0.45;
        for i in 0..6 {
            let blink = i == full - 1 && fading && (time * 4.0) as i32 % 2 == 0;
            let on = i < full && !blink;
            if view.unit < 0.85 {
                // Too few cells for five points.
                let ink = tone(6, if on { 1.0 } else { 0.16 });
                f.over(f.w - 3 - i * 3, 1, '★', ink);
                continue;
            }
            let at = (
                -view.left() - 6.0 - i as f32 * 8.0,
                view.local(0.0, 0.0).1 + 6.0,
            );
            let star = |p: Point| polygon((p.0 - at.0, p.1 - at.1), &outline);
            let area = (at.0 - 4.0, at.1 - 4.0, at.0 + 4.0, at.1 + 4.0);
            stamp(f, view, area, star, |_| {
                tone(6, if on { 1.0 } else { 0.14 })
            });
        }
    }
}

impl Piece for Liberty {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        let towers = &self.towers;
        self.dark.show(f, &view, |p| city(p, towers, false));
        self.lit.prepare(&view, |p| city(p, towers, true));

        let t = ctx.time;
        if ctx.click.is_some() {
            self.wanted = (self.wanted.ceil() + 1.0).min(6.0);
        }
        self.wanted = (self.wanted - ctx.dt * 0.16).max(0.0);
        let heat = f32::from(u8::from(self.wanted > 0.0));
        self.sirens = ease(self.sirens, heat, 3.0, ctx.dt);
        for (i, level) in self.levels.iter_mut().enumerate() {
            let heard = ctx.audio.bands[i * 3];
            let rate = if heard > *level { 20.0 } else { 4.5 };
            *level = ease(*level, heard, rate, ctx.dt);
        }
        // On its own the crew sweeps the river. Otherwise it goes where you look.
        let patrol = ((t * 0.17).sin() * 52.0, 24.0 + (t * 0.31).sin() * 5.0);
        let aim = ctx.mouse.map_or(patrol, |at| view.cell(at));
        let rate = if ctx.mouse.is_some() { 4.0 } else { 1.2 };
        self.aim = (
            ease(self.aim.0, aim.0, rate, ctx.dt),
            ease(self.aim.1, aim.1, rate, ctx.dt),
        );
        let post = (
            self.aim.0 * 0.72 + 15.0 + (t * 0.5).sin() * 3.0,
            -28.0 + (t * 0.8).sin() * 1.4,
        );
        self.craft = (
            ease(self.craft.0, post.0, 1.3, ctx.dt),
            ease(self.craft.1, post.1, 1.3, ctx.dt),
        );

        let (from, to) = (self.craft, self.aim);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = dx.hypot(dy).max(6.0);
        reveal(f, &view, &self.lit, |p| {
            let (px, py) = (p.0 - from.0, p.1 - from.1);
            let along = (px * dx + py * dy) / long;
            let across = (px * dy - py * dx).abs() / long;
            let spot = (along - long).hypot(across);
            along > 1.5 && along < long && across < 0.6 + along * 0.115 || spot < 0.6 + long * 0.115
        });
        self.windows(f, &view, t);
        self.river(f, &view, ctx);
        self.chase(f, &view, t);
        self.helicopter(f, &view, t);

        // Rain falls in one colour and never in straight rows.
        let (w, h) = (f.w as f32, f.h as f32);
        for i in 0..(f.w * f.h / 95).clamp(16, 160) {
            let key = hash(i as u32 * 11 + 1);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let fall = (unit(0) + t * (0.95 + unit(8) * 0.5)).fract();
            let x = unit(16) * w * 1.2 - fall * h * 0.24 + unit(24) * 7.0;
            f.over(
                x.rem_euclid(w) as i32,
                (fall * h) as i32,
                '╱',
                tone(3, 0.72),
            );
        }
        self.stars(f, &view, t);
    }
}
