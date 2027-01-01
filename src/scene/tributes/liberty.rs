//! For Grand Theft Auto IV. A city across the river, late, in the rain, with a
//! train on the bridge and a ferry on the water. A helicopter follows the
//! pointer, and every click makes it more serious.

use crate::{
    audio::BANDS,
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

impl Tower {
    /// Setbacks, domes and spires, so that no two roofs match.
    fn crown(&self, x: f32) -> f32 {
        let half = (self.right - self.left) * 0.5;
        let away = (x - self.left - half).abs();
        let step = |reach: f32, tall: f32| if away < half * reach { tall } else { 0.0 };
        match (self.near, self.key >> 4 & 7) {
            // Steps up to a mast.
            (false, 0) => step(0.72, 2.0) + step(0.42, 2.6) + step(0.12, 8.0),
            (false, 1) => step(0.10, 10.0).max((1.0 - away / half).max(0.0) * 7.0),
            (false, 2) => (1.0 - (away / half).powi(2)).max(0.0).sqrt() * 4.4,
            (false, 3) => (1.0 - away / half) * 4.6,
            (false, 4) => step(0.66, 3.0),
            // A roof cut at a slant.
            (false, 5) => (x - self.left) / half * 2.4,
            // Water tanks stand on the older roofs in front.
            (true, 0 | 1) => {
                let tank = (x - self.left - half * 0.7).abs();
                if tank < 1.7 { 3.6 - tank * 0.5 } else { 0.0 }
            }
            (true, 2) => step(0.5, 2.0),
            (true, 3) => step(0.08, 5.0),
            _ => 0.0,
        }
    }

    /// Where a warning light belongs, on whatever stands highest.
    fn tip(&self) -> Option<Point> {
        let middle = (self.left + self.right) * 0.5;
        let mast = !self.near && self.key >> 4 & 7 < 2;
        mast.then(|| (middle, self.top - self.crown(middle) - 0.6))
    }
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
    rooms: Vec<(i32, i32, usize, f32)>,
    seen: Option<View>,
}

fn sky(y: f32) -> Rgb {
    // Smog holds the glow of the streets close to the ground.
    let low = smooth(-36.0, SHORE, y);
    ramp(0x0c121b, 0xa8713c, low * low * 0.86)
}

/// The green lady at the mouth of the river, coffee in hand.
fn statue(p: Point) -> Option<Rgb> {
    let p = ((p.0 - 59.0) / 1.14, (p.1 - SHORE) / 1.14 + SHORE);
    let stone = |light: u32| Some(hex(light));
    // A star of old walls, a stepped base, and a tall plinth with a balcony.
    let island = polygon(
        p,
        &[
            (-17.0, 17.4),
            (-13.0, 14.6),
            (-8.0, 14.6),
            (-7.0, 13.2),
            (7.0, 13.2),
            (8.0, 14.6),
            (13.0, 14.6),
            (17.0, 17.4),
        ],
    );
    let plinth = polygon(p, &[(-5.4, 13.4), (-4.1, 6.6), (4.1, 6.6), (5.4, 13.4)]);
    let ledge = slab(p, (0.0, 6.2), (5.0, 0.7), 0.1).min(slab(p, (0.0, 10.4), (5.2, 0.4), 0.0));
    if ledge < 0.0 {
        return stone(if p.0 < 1.0 { 0x6a5a4a } else { 0x3a3430 });
    }
    if island.min(plinth) < 0.0 {
        let door = plinth < 0.0 && p.0.abs() < 1.1 && p.1 > 11.4;
        return stone(if door {
            0x120d09
        } else if p.0 < -1.5 {
            0x3a3430
        } else {
            0x201e1e
        });
    }
    let robe = polygon(
        p,
        &[
            (-4.4, 5.8),
            (-3.4, 0.0),
            (-3.2, -4.6),
            (-3.6, -7.0),
            (-1.6, -8.6),
            (1.8, -8.6),
            (3.6, -6.4),
            (3.2, -2.0),
            (4.6, 5.8),
        ],
    );
    let arm = segment(p, (-2.6, -7.4), (-4.9, -11.4)).min(segment(p, (-4.9, -11.4), (-5.2, -15.6)))
        - 1.05;
    let held = segment(p, (3.0, -6.2), (4.6, -2.6)) - 1.15;
    let tablet = polygon(p, &[(2.8, -5.4), (5.6, -6.2), (6.6, -1.4), (3.8, -0.6)]);
    let neck = segment(p, (0.1, -10.2), (0.1, -8.0)) - 0.95;
    let head = ((p.0 - 0.1) / 1.65).hypot((p.1 + 11.4) / 2.1) * 1.65 - 1.65;
    // Seven points would blur together at this size, so she has five.
    let crown = (-2..=2)
        .map(|i| {
            let (s, c) = (i as f32 * 0.66).sin_cos();
            let at = |r: f32| (0.1 + s * r, -12.4 - c * r);
            segment(p, at(1.4), at(4.6)) - 0.38
        })
        .fold(f32::MAX, f32::min);
    // A paper cup with a lid and a sleeve.
    let cup = polygon(
        p,
        &[(-6.9, -20.0), (-3.7, -20.0), (-4.2, -16.0), (-6.4, -16.0)],
    );
    let lid = slab(p, (-5.3, -20.3), (2.0, 0.5), 0.1);
    if cup.min(lid) < 0.0 {
        let sleeve = p.1 > -18.9 && p.1 < -17.0;
        return stone(if sleeve { 0xa8713c } else { 0xfff3d2 });
    }
    let copper = |light: f32| Some(ramp(0x1a2a28, 0x86b8a4, light));
    if tablet < 0.0 {
        return copper(if tablet > -0.5 { 0.92 } else { 0.52 });
    }
    if head.min(neck).min(crown) < 0.0 {
        let band = head < 0.0 && (p.1 + 12.7).abs() < 0.45;
        let eyes = head < 0.0 && (p.1 + 11.5).abs() < 0.35 && (p.0.abs() - 0.7).abs() < 0.4;
        return copper(if band || eyes {
            0.34
        } else if p.0 < 0.5 {
            1.0
        } else {
            0.62
        });
    }
    if arm.min(held) < 0.0 {
        return copper(if p.0 < -5.0 || held < 0.0 && p.0 < 3.4 {
            1.0
        } else {
            0.66
        });
    }
    (robe < 0.0).then(|| {
        // Heavy cloth hangs from the left shoulder in long folds.
        let fold = (p.0 * 1.7 + p.1 * 0.34).sin();
        let light = 0.74 - p.0 * 0.07 + if fold > 0.45 { 0.20 } else { -0.10 };
        let light = if fold < -0.6 { light - 0.22 } else { light };
        ramp(0x1a2a28, 0x86b8a4, (light * 8.0).round() / 8.0)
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
        let crown = tower.crown(x);
        if y > tower.top - crown {
            let roof = y < tower.top;
            // Light from the street side catches one face of each building.
            let face = x < lerp(tower.left, tower.right, 0.30);
            let ledge = tower.key >> 9 & 3 == 0 && (y - tower.top).rem_euclid(9.0) < 0.8;
            color = match (tower.near, lit) {
                // Distance fades the far row into the haze.
                (false, false) => {
                    let haze = smooth(-16.0, SHORE, y);
                    if face || roof || ledge {
                        ramp(0x06070a, 0x3a3430, 0.62 + haze * 0.38)
                    } else {
                        ramp(0x06070a, 0x3a3430, 0.40 + haze * 0.34)
                    }
                }
                (true, false) => hex(if roof || ledge {
                    0x24201f
                } else if face {
                    0x1a1819
                } else {
                    0x0e0e11
                }),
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

/// The round front of the helicopter.
fn cabin(q: Point) -> f32 {
    ((q.0 - 0.9) / 4.4).hypot(q.1 / 2.5) * 2.5 - 2.5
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
            rooms: Vec::new(),
            seen: None,
        }
    }

    /// Which cells are windows, and of which building, for the size on screen.
    fn survey(&mut self, f: &Frame, view: &View) {
        self.rooms.clear();
        for (index, tower) in self.towers.iter().enumerate() {
            let (from, to) = (
                view.col(tower.left).ceil() as i32,
                view.col(tower.right) as i32,
            );
            let (top, bottom) = (
                view.row(tower.top).ceil() as i32,
                view.row(SHORE - 0.9) as i32,
            );
            // Windows stand in straight columns, closer together on some fronts.
            let every = 2 + (tower.key >> 13 & 1) as i32 * i32::from(to - from > 9);
            let floors = 1 + (tower.key >> 15 & 3 == 0) as i32;
            for y in (top + 1..bottom).filter(|y| (y - top) % floors == 0) {
                for x in (from + 1..to - 1).filter(|x| (x - from) % every == 1) {
                    // Buildings in front hide the ones behind.
                    let hidden = !tower.near
                        && self.towers.iter().any(|other| {
                            other.near
                                && x as f32 + 1.0 > view.col(other.left)
                                && (x as f32) < view.col(other.right)
                                && y as f32 + 1.0 > view.row(other.top - 3.6)
                        });
                    let wall = f.cell(x, y).is_some_and(|cell| cell.flat().is_some());
                    if wall && !hidden && (0..view.w).contains(&x) && y >= 0 {
                        let height = (bottom - y) as f32 / (bottom - top).max(1) as f32;
                        self.rooms.push((x, y, index, height));
                    }
                }
            }
        }
    }

    /// Lit rooms. Every window in a tower shares its wall's two colours, so a
    /// whole floor is one run however many people are awake.
    fn windows(&self, f: &mut Frame, time: f32) {
        for &(x, y, index, height) in &self.rooms {
            let tower = &self.towers[index];
            let level = self.levels[index % self.levels.len()];
            // Sound climbs the building floor by floor.
            let playing = level > 0.06 && height < level * 1.25;
            let key = hash(tower.key ^ (x * 131 + y * 7919) as u32);
            // Now and then somebody gets up or goes to bed, and some floors are
            // all lit because nobody in an office turns anything off.
            let shift = (time * 0.05 + (key >> 8 & 255) as f32 / 255.0) as u32;
            let office = hash(tower.key ^ (y as u32 * 977)) % 9 == 0;
            let awake = if tower.near { 4 } else { 5 };
            let on = office || hash(key ^ shift) % 10 < if playing { 9 } else { awake };
            if on {
                let light = if playing {
                    1.0
                } else if tower.near {
                    0.78
                } else {
                    0.62
                };
                f.over(x, y, if tower.near { '▖' } else { '▘' }, tone(LAMP, light));
            }
        }
        // Warning lights on the masts breathe in turn.
        for (i, tip) in self.towers.iter().filter_map(Tower::tip).enumerate() {
            let view = self.seen.as_ref();
            let glow = (time * 1.7 + i as f32 * 1.3).sin();
            if let Some(view) = view.filter(|_| glow > 0.1) {
                let (x, y) = (view.col(tip.0) as i32, view.row(tip.1) as i32);
                f.over(x, y, '▪', tone(RED, 0.55 + glow * 0.45));
            }
        }
    }

    /// Traffic and a lit train on the bridge, and a ferry on its way across.
    fn traffic(&self, f: &mut Frame, view: &View, time: f32) {
        let deck = |x: f32| 6.0 + (x + 40.0) * 0.03;
        let edge = view.left();
        for car in 0..9 {
            let key = hash(car * 41 + 9);
            let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            let span = -32.0 - edge + 4.0;
            let way = if car % 2 == 0 { 1.0 } else { -1.0 };
            let along = (unit(0) + way * time * (0.045 + unit(8) * 0.03)).rem_euclid(1.0);
            let x = edge - 2.0 + along * span;
            let (col, row) = (view.col(x) as i32, view.row(deck(x) - 1.9) as i32);
            if x < -35.0 {
                // White lights coming in, red ones going home.
                let ink = if way > 0.0 {
                    tone(6, 0.95)
                } else {
                    tone(RED, 0.8)
                };
                f.over(col, row, if view.unit > 1.0 { '▂' } else { '·' }, ink);
            }
        }
        // The train runs under the road, all its windows lit.
        let trip = (time / 23.0).fract();
        let front = edge - 6.0 + trip * 2.6 * (-32.0 - edge);
        let train = |p: Point| {
            let y = deck(p.0) + 2.9;
            let (from, to) = (front - 34.0, front);
            slab(p, ((from + to) * 0.5, y), (17.0, 1.35), 0.4).max(p.0 + 34.6)
        };
        if front - 34.0 < -34.0 {
            let area = (front - 36.0, 4.0, front.min(-34.0) + 2.0, 13.0);
            stamp(f, view, area, train, |_| tone(3, 0.30));
            for col in view.col(front - 33.0) as i32..view.col(front) as i32 {
                let x = view.local(col as f32 + 0.5, 0.0).0;
                let seat = (x - front).rem_euclid(8.4);
                if x < -35.5 && seat > 1.2 && seat < 7.2 {
                    f.over(col, view.row(deck(x) + 2.6) as i32, '▄', tone(LAMP, 0.95));
                }
            }
        }
        // The ferry takes its time.
        let x = ((time * 1.9 + 60.0).rem_euclid(-edge * 2.0 + 40.0)) + edge - 20.0;
        let y = 24.0 + (time * 0.9).sin() * 0.35;
        let hull = |p: Point| {
            let q = (p.0 - x, p.1 - y);
            polygon(q, &[(-10.5, -0.6), (10.5, -0.6), (8.6, 2.0), (-8.6, 2.0)])
        };
        let decks = |p: Point| {
            let q = (p.0 - x, p.1 - y);
            slab(q, (0.0, -2.0), (8.6, 1.5), 0.2)
                .min(slab(q, (0.4, -4.6), (5.8, 1.2), 0.2))
                .min(slab(q, (-2.0, -7.0), (1.1, 1.6), 0.1))
        };
        let area = (x - 12.0, y - 10.0, x + 12.0, y + 3.0);
        stamp(f, view, area, decks, |_| tone(2, 0.55));
        stamp(f, view, area, hull, |_| tone(2, 0.10));
        for (dy, wide) in [(-2.0, 7.6), (-4.6, 4.8)] {
            let row = view.row(y + dy) as i32;
            for col in view.col(x - wide) as i32..view.col(x + wide) as i32 {
                if (col - view.col(x) as i32) % 2 == 0 {
                    f.over(col, row, '▖', tone(LAMP, 0.95));
                }
            }
        }
        // Steam from the cup.
        for i in 0..3 {
            let age = (time * 0.33 + i as f32 / 3.0).fract();
            let at = (
                53.0 + (time * 0.9 + i as f32 * 2.0 + age * 4.0).sin() * (0.6 + age * 1.6),
                -25.6 - age * 6.0,
            );
            let puff = |p: Point| disc(p, at, 0.7 + age * 0.9);
            let area = (at.0 - 2.4, at.1 - 2.4, at.0 + 2.4, at.1 + 2.4);
            stamp(f, view, area, puff, |_| tone(3, 0.52 - age * 0.34));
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
        let local = |p: Point| ((p.0 - x) * way, p.1 - y);
        let body = |p: Point| {
            let q = local(p);
            let cabin = cabin(q);
            let tail = polygon(
                q,
                &[(-2.0, -1.6), (-11.0, -1.2), (-11.0, -0.4), (-2.0, 1.2)],
            );
            let fin = polygon(
                q,
                &[(-10.0, -1.0), (-12.4, -4.2), (-11.2, -4.2), (-8.6, -1.0)],
            );
            let mast = segment(q, (0.4, -2.4), (0.4, -3.6)) - 0.5;
            let skid = segment(q, (-3.0, 3.6), (4.4, 3.6)) - 0.26;
            let strut =
                segment(q, (-1.6, 1.8), (-2.0, 3.6)).min(segment(q, (2.0, 1.8), (2.6, 3.6))) - 0.24;
            cabin.min(tail).min(fin).min(mast).min(skid).min(strut)
        };
        let area = (x - 14.0, y - 6.0, x + 14.0, y + 6.0);
        stamp(f, view, area, body, |p| {
            let q = local(p);
            if q.0 > 1.2 && q.1 < 0.2 && q.1 > -1.8 {
                // The glass of the cockpit.
                tone(3, 0.90)
            } else {
                tone(3, if q.1 < -0.6 { 0.44 } else { 0.24 })
            }
        });
        // The rotor is a blur that flickers between two lengths.
        let wide = if (time * 30.0) as i32 % 2 == 0 {
            10.0
        } else {
            6.5
        };
        let rotor = |p: Point| segment(p, (x - wide, y - 4.0), (x + wide, y - 4.0)) - 0.28;
        stamp(f, view, area, rotor, |_| tone(3, 0.9));
        if (time * 1.6).fract() < 0.28 {
            let lamp = |p: Point| disc(p, (x - way * 11.0, y - 0.8), 0.9);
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
        if self.dark.show(f, &view, |p| city(p, towers, false)) {
            self.seen = Some(view);
            self.survey(f, &view);
        }
        let towers = &self.towers;
        self.lit.prepare(&view, |p| city(p, towers, true));

        let t = ctx.time;
        if ctx.click.is_some() {
            self.wanted = (self.wanted.ceil() + 1.0).min(6.0);
        }
        self.wanted = (self.wanted - ctx.dt * 0.16).max(0.0);
        let heat = f32::from(u8::from(self.wanted > 0.0));
        self.sirens = ease(self.sirens, heat, 3.0, ctx.dt);
        for (i, level) in self.levels.iter_mut().enumerate() {
            let heard = ctx.audio.bands[i * (BANDS / 10)];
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
        self.windows(f, t);
        self.river(f, &view, ctx);
        self.traffic(f, &view, t);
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
