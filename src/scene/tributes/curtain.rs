//! For Eminem. A stage before the first line: red curtains, one light, somebody
//! in a hood, a microphone on its cable, and a crowd that knows every word.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, blend, ease, hex, lerp, polygon, ramp, reveal, scale, segment,
        slab, smooth, spline, stamp, strata, turn,
    },
    scene::hash,
    terminal::Frame,
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

const CROWD: usize = 4;

pub fn scheme() -> Scheme {
    Scheme::custom(
        0x060406,
        [0xffc766, 0xffd9a0, 0xe8343c, 0xa98d86, 0xfff1de],
        &[
            (0x0d0204, 0xe02a34),
            (0x0a0706, 0xffe6b6),
            (0x080504, 0x8a5430),
            (0x0e0f12, 0xf7f9fc),
            (0x030203, 0x2b1d2a),
            (0x1a0f05, 0xf2b94e),
            (0x0a0706, 0x5a4632),
        ],
    )
}

const FLOOR: f32 = 22.0;
const HANG: Point = (0.0, -46.0);
const CABLE: f32 = 45.0;
/// How large the microphone is drawn.
const SIZE: f32 = 0.74;

pub struct Curtain {
    dark: Picture,
    lit: Picture,
    aim: f32,
    swing: f32,
    speed: f32,
    bounce: f32,
    flashes: Vec<(Point, f32)>,
    beat: f32,
    seed: u32,
    /// When the crowd last moved, and how much.
    stir: (f32, f32),
}

/// Distance from the middle to the edge of the drawn curtain at a height.
fn hem(y: f32) -> f32 {
    if y < 10.0 {
        lerp(23.0, 50.0, smooth(-38.0, 10.0, y).powf(1.5))
    } else {
        lerp(50.0, 46.0, smooth(10.0, 24.0, y))
    }
}

/// The cloth at a height: where a fold catches the light, and where it turns
/// away. A row holds just these two reds, and the width of a fold shades it.
fn cloth(level: f32, raised: bool, lit: bool) -> Rgb {
    let drop = smooth(34.0, -30.0, level);
    let light = if raised {
        0.50 + drop * 0.30
    } else {
        0.17 + drop * 0.10
    };
    scale(hex(0xe02a34), if lit { light * 1.3 } else { light })
}

/// Somebody with their hood up, head down and hands in the front pocket. Lit from
/// straight above, so there is no face to see.
fn figure(p: Point, lit: bool) -> Option<Rgb> {
    let (x, y) = (p.0, p.1 - FLOOR - 3.4);
    let side = (x.abs(), y);
    if side.0 > 14.0 || !(-47.0..1.0).contains(&y) {
        return None;
    }
    let cloth = |light: f32| {
        // Out of the light only an outline is left of him.
        let light = if lit { light } else { light * 0.16 + 0.02 };
        Some(ramp(0x0e0f12, 0xf7f9fc, (light * 14.0).round() / 14.0))
    };
    let hood = spline(
        &[
            (0.0, -45.6),
            (3.6, -44.4),
            (5.6, -40.6),
            (5.9, -36.6),
            (7.6, -33.4),
            (0.0, -31.0),
            (-7.6, -33.4),
            (-5.9, -36.6),
            (-5.6, -40.6),
            (-3.6, -44.4),
        ],
        4,
    );
    let hood = polygon((x, y), &hood);
    if hood < 0.0 {
        let opening = (x / 3.5).hypot((y + 37.8) / 4.6);
        if opening < 1.0 {
            // A chin and the tip of a nose are all the light finds.
            let chin = (x / 1.9).hypot((y + 34.6) / 0.95) < 1.0;
            let nose = (x / 0.8).hypot((y + 37.4) / 0.8) < 1.0;
            return if lit && (chin || nose) {
                Some(ramp(0x0a0706, 0xffe6b6, 0.42))
            } else {
                cloth(0.0)
            };
        }
        return cloth(if opening < 1.28 {
            0.20
        } else if y < -42.6 {
            0.74
        } else if x < -3.0 {
            0.50
        } else {
            0.34
        });
    }
    // Two cords hang from the hood, over the pocket and the sleeves.
    if segment(side, (2.3, -32.6), (2.6, -25.6)) < 0.42 {
        return cloth(0.86);
    }
    let arms =
        segment(side, (9.0, -29.4), (11.2, -21.6)).min(segment(side, (11.2, -21.6), (6.4, -17.4)))
            - 2.5;
    let torso = polygon(
        side,
        &[
            (0.0, -33.4),
            (6.8, -32.6),
            (10.6, -29.8),
            (9.6, -22.0),
            (8.8, -13.6),
            (0.0, -13.0),
        ],
    );
    let pocket = polygon(
        side,
        &[(0.0, -21.0), (5.0, -21.0), (7.4, -15.6), (0.0, -15.6)],
    );
    if arms < 0.0 {
        let top = segment(side, (8.0, -30.6), (11.6, -27.0)) < 1.5;
        let crease = segment(side, (10.2, -22.6), (12.8, -20.8)) < 0.45;
        return cloth(if top {
            0.72
        } else if crease {
            0.12
        } else if x < 0.0 {
            0.42
        } else {
            0.28
        });
    }
    if torso < 0.0 {
        let hem = y > -15.0;
        let shoulder = y < -30.6;
        return cloth(if hem {
            0.14
        } else if shoulder {
            0.66
        } else if pocket < 0.0 {
            if pocket > -0.6 { 0.12 } else { 0.34 }
        } else if (x + 3.0).abs() < 0.5 && y > -28.0
            || segment((x, y), (4.0, -27.0), (6.0, -20.0)) < 0.5
        {
            0.14
        } else if x < -2.0 {
            0.36
        } else {
            0.24
        });
    }
    let legs = segment(side, (3.9, -13.6), (4.4, -2.6)) - 3.0;
    if legs < 0.0 && y < -1.8 {
        let knee = segment(side, (2.4, -7.4), (5.6, -6.8)) < 0.5;
        let light = if knee {
            0.10
        } else if x < 0.0 {
            0.30
        } else {
            0.20
        };
        return cloth(light * 0.62);
    }
    let shoe = polygon(
        side,
        &[
            (1.6, -2.4),
            (6.4, -2.4),
            (8.6, -0.6),
            (8.6, 0.6),
            (1.6, 0.6),
        ],
    );
    if shoe < 0.0 {
        return cloth(if y > -0.5 { 0.50 } else { 0.92 });
    }
    None
}

fn stage(p: Point, view: &View, lit: bool) -> Rgb {
    let (x, level) = (p.0.abs(), view.level(p.1));
    if let Some(color) = figure(p, lit) {
        return color;
    }
    let mut color = if lit {
        // Dust in the air is what makes a beam visible.
        blend(hex(0x4a3a2a), hex(0x2b2119), smooth(-40.0, 20.0, level))
    } else {
        blend(hex(0x060406), hex(0x0e0a0d), smooth(-40.0, 20.0, level))
    };
    if p.1 > FLOOR {
        let near = smooth(FLOOR, 40.0, p.1);
        let board = (p.1 - FLOOR) / (1.0 + near * 3.0);
        color = blend(hex(0x3c2414), hex(0x1c110a), near);
        if board.fract() < 0.14 {
            color = hex(0x140b07);
        }
        if lit {
            color = blend(color, hex(0xffe6b6), 0.72);
        }
    }
    let edge = hem(p.1);
    if x > edge && p.1 < 26.0 {
        // Folds run down from the rail and gather at the tie.
        let across = ((x - edge) / (78.0 - edge)).max(0.0).powf(0.8);
        let fold = (across * 34.0).sin() + (across * 13.0).sin() * 0.35;
        color = cloth(level, fold > 0.12, lit);
        if (p.1 - 10.0 - (x - edge) * 0.10).abs() < 1.3 && x < edge + 15.0 {
            color = hex(0xd99a35);
        }
    }
    // A swagged valance with a gold fringe along its lower edge.
    let swag = (p.0 / 25.0 + 0.5).rem_euclid(1.0) - 0.5;
    let low = -26.5 - swag * swag * 30.0;
    if p.1 < low {
        let fold = ((p.1 - low) * 0.9 + swag * swag * 9.0).sin();
        color = cloth(level, fold > 0.0, false);
        if p.1 > low - 1.9 {
            color = hex(0xd99a35);
        }
    }
    color
}

impl Curtain {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            dark: Picture::flat(scheme),
            lit: Picture::flat(scheme),
            aim: 0.0,
            swing: 0.35,
            speed: 0.0,
            bounce: 0.0,
            flashes: Vec::new(),
            beat: 0.0,
            seed: 1,
            stir: (-1.0, 0.0),
        }
    }

    fn microphone(&self, f: &mut Frame, view: &View) {
        let hung = |p: Point| turn((p.0 - HANG.0, p.1 - HANG.1), self.swing);
        // The body is measured from the end of the cable.
        let place = |p: Point| {
            let (x, y) = hung(p);
            (x / SIZE, (y - CABLE) / SIZE)
        };
        let (s, c) = self.swing.sin_cos();
        let end = (HANG.0 + s * CABLE, HANG.1 + c * CABLE);
        let area = (end.0 - 13.0, end.1 - 11.0, end.0 + 13.0, end.1 + 13.0);
        // A thin cable, then the body, the grille and its ribs.
        let cable = |p: Point| segment(hung(p), (0.0, 0.0), (0.0, CABLE)) - 0.42;
        let reach = (end.0.min(0.0) - 2.0, HANG.1, end.0.max(0.0) + 2.0, end.1);
        stamp(f, view, reach, cable, |_| tone(3, 0.38));
        let neck = |p: Point| slab(place(p), (0.0, -2.0), (2.1, 3.0), 0.8);
        stamp(f, view, area, neck, |_| tone(3, 0.55));
        // A dark line around it keeps it apart from whoever stands behind.
        let shell = |p: Point| slab(place(p), (0.0, 7.0), (6.4, 9.2), 5.2) * SIZE;
        stamp(f, view, area, |p| shell(p) - 0.7, |_| tone(3, 0.0));
        stamp(f, view, area, shell, |p| {
            let (x, _) = place(p);
            tone(
                3,
                if x < -3.6 {
                    1.0
                } else if x > 3.2 {
                    0.50
                } else {
                    0.82
                },
            )
        });
        let ribs = |p: Point| {
            let (x, y) = place(p);
            let y = y - 7.0;
            let slot = ((y / 3.6).round() * 3.6 - y).abs() - 0.78;
            slot.max(slab((x, y), (0.0, 0.0), (4.6, 7.2), 3.6)) * SIZE
        };
        stamp(f, view, area, ribs, |_| tone(3, 0.08));
        let band = |p: Point| slab(place(p), (0.0, 7.0), (6.9, 1.1), 0.3) * SIZE;
        stamp(f, view, area, band, |_| tone(5, 0.95));
    }

    /// The front rows as one silhouette, with a few hands in the air.
    fn crowd(&self, f: &mut Frame, view: &View, t: f32) {
        // They stand still and wait until something plays.
        let sway = (self.stir.1 * 7.0).min(1.0) * 0.5 + self.stir.1 * 3.2;
        let height = |x: f32| {
            let mut top = 0.0_f32;
            for near in -1..=1 {
                let seat = (x / 7.4).round() as i32 + near;
                let key = hash(seat as u32 ^ 0x9e1);
                let unit = |shift: u32| (key >> shift & 255) as f32 / 255.0;
                let at = seat as f32 * 7.4 + (unit(0) - 0.5) * 3.0;
                let lag = unit(8) * 0.9;
                let jump = (t * 2.1 - lag * 2.0).sin() * sway;
                let tall = 6.0 + unit(16) * 3.0 + jump;
                let dx = x - at;
                let head = tall + (1.0 - (dx / 2.6).powi(2)).max(0.0).sqrt() * 2.9;
                let shoulder = tall - 1.4 - dx.abs() * 0.35;
                top = top.max(shoulder);
                if dx.abs() < 2.6 {
                    top = top.max(head);
                }
                if key.is_multiple_of(3) {
                    // An arm, and a fist at the end of it.
                    let side = if key & 64 == 0 { 3.9 } else { -3.9 };
                    let wave = (t * 2.1 - lag * 2.0).cos() * sway * 0.4;
                    let arm = (dx - side - wave).abs();
                    let raise = 15.0 + unit(24) * 3.0 + jump * 1.6;
                    if arm < 0.9 {
                        top = top.max(raise);
                    } else if arm < 1.5 {
                        top = top.max(raise - 0.7);
                    }
                }
            }
            top
        };
        let bottom = view.bottom() + 1.0;
        for col in 0..f.w {
            let x = view.local(col as f32 + 0.5, 0.0).0;
            let y = bottom - height(x);
            strata(
                f,
                col,
                &[
                    (view.row(y), tone(CROWD, 0.85)),
                    (view.row(y + 1.0), tone(CROWD, 0.12)),
                    (view.row(bottom), INK),
                ],
            );
        }
    }
}

impl Piece for Curtain {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        self.dark.show(f, &view, |p| stage(p, &view, false));
        self.lit.prepare(&view, |p| stage(p, &view, true));

        // The light waits in the middle of the stage until you point somewhere.
        let mic = HANG.0 + self.swing.sin() * CABLE;
        let target = ctx.mouse.map_or(0.0, |at| view.cell(at).0);
        self.aim = ease(self.aim, target.clamp(-52.0, 52.0), 4.0, ctx.dt);
        let hit = ctx.audio.beat > self.beat + 0.2;
        self.beat = ctx.audio.beat;
        self.bounce = ease(
            self.bounce,
            ctx.audio.bass * 0.7 + ctx.audio.beat * 0.5,
            9.0,
            ctx.dt,
        );
        let dt = ctx.dt.min(0.04);
        if let Some(at) = ctx.click {
            let x = view.cell(at).0;
            self.speed += if x > mic { -2.4 } else { 2.4 };
        }
        if hit {
            self.speed += if self.speed < 0.0 { -0.28 } else { 0.28 };
        }
        // Gravity, a little drag, and a draught so it never quite hangs still.
        self.speed -= (self.swing * 6.2 + self.speed * 0.22) * dt;
        self.speed += (ctx.time * 0.9).sin() * 0.16 * dt;
        self.swing = (self.swing + self.speed * dt).clamp(-1.1, 1.1);

        let (aim, wide) = (self.aim, 17.0 + self.stir.1 * 3.0);
        let rig = (aim * 0.25, -52.0);
        reveal(f, &view, &self.lit, |p| {
            if p.1 > FLOOR + 2.0 {
                let pool = ((p.0 - aim) / wide).hypot((p.1 - FLOOR - 4.0) / 5.2);
                return pool < 1.0;
            }
            let t = (p.1 - rig.1) / (FLOOR + 4.0 - rig.1);
            p.1 > -27.0 && (p.0 - lerp(rig.0, aim, t)).abs() < t * wide
        });
        self.microphone(f, &view);

        if ctx.click.is_some() || hit {
            let count = if ctx.click.is_some() { 7 } else { 2 };
            for _ in 0..count {
                self.seed = self.seed.wrapping_add(0x9e37);
                let key = hash(self.seed);
                let x = (key % 1400) as f32 / 10.0 - 70.0;
                let y = view.bottom() - 4.0 - (key >> 16 & 7) as f32;
                self.flashes.push(((x, y), (key >> 20 & 15) as f32 * -0.03));
            }
        }
        for flash in &mut self.flashes {
            flash.1 += ctx.dt;
        }
        self.flashes.retain(|flash| flash.1 < 0.16);
        // Everyone at once is a lot of picture, so they move on every other frame.
        let tick = (ctx.time * 30.0).floor();
        if tick != self.stir.0 {
            self.stir = (tick, self.bounce);
        }
        self.crowd(f, &view, tick / 30.0);
        for ((x, y), age) in &self.flashes {
            if *age > 0.0 {
                let size = 2.6 * (1.0 - age / 0.16);
                let star = |p: Point| {
                    let (dx, dy) = ((p.0 - x).abs(), (p.1 - y).abs());
                    (dx * dy * 3.0 + dx.max(dy)) - size
                };
                let area = (x - 4.0, y - 4.0, x + 4.0, y + 4.0);
                stamp(f, &view, area, star, |_| tone(1, 1.0));
            }
        }
    }
}
