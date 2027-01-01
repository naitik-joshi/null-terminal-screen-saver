//! For Metal Gear Solid. Two people on a radio channel, and a dial that drifts
//! off it when you touch it. Click, and somebody has heard you.

use crate::{
    canvas::{
        Picture, Point, Rgb, View, disc, ease, hex, polygon, segment, slab, smooth, spline, stamp,
        strata,
    },
    scene::hash,
    terminal::{Cell, Frame},
    theme::{INK, Scheme, tone},
};

use super::{Piece, SceneFrame};

/// Shades of the screen, and the same screen once the alarm is up.
const CALM: usize = 0;
const ALARM: usize = 1;
const SHADES: [[u32; 6]; 2] = [
    [0x03110c, 0x0a2a1d, 0x14523a, 0x259267, 0x4fdc9c, 0xc4ffe0],
    [0x140304, 0x320a0c, 0x641518, 0xa82a28, 0xf45848, 0xffd9c8],
];
const HOME: f32 = 140.85;
const FRAMES: [f32; 2] = [-50.0, 50.0];
const LINE: f32 = -8.0;

pub fn scheme() -> Scheme {
    Scheme::custom(
        SHADES[0][0],
        [0x4fdc9c, 0x8fe8bf, 0xff6a56, 0x2f9e72, 0xd6ffe9],
        &[
            (SHADES[0][0], SHADES[0][4]),
            (SHADES[1][0], SHADES[1][4]),
            (SHADES[0][4], SHADES[0][5]),
            (SHADES[1][4], SHADES[1][5]),
        ],
    )
}

pub struct Codec {
    screens: [Picture; 2],
    tuned: f32,
    held: Option<(i32, i32)>,
    still: f32,
    level: f32,
    wave: [f32; 24],
    alarm: Option<f32>,
}

/// What both faces share, lit from the left: the eyes, nose and hollows.
fn features(p: Point, jaw: f32, turn: f32) -> usize {
    let (x, y) = p;
    let side = (x.abs(), y);
    let mut shade = if x < turn { 4 } else { 3 };
    // The far cheek and the edge of the jaw fall away from the light.
    if x > 5.4 + y * 0.06 || jaw > -0.9 && y > 1.0 {
        shade = 2;
    }
    if segment(side, (5.6, 0.4), (3.9, 3.4)) < 0.55 {
        shade -= 1;
    }
    // Bags under the eyes: neither of them sleeps much.
    if segment(side, (2.4, -1.5), (5.2, -1.9)) < 0.42 {
        shade = if x < turn { 3 } else { 2 };
    }
    // The shadow of the brow, the white of the eye and the eye itself.
    if ((side.0 - 3.8) / 2.5).hypot((y + 3.8) / 1.7) < 1.0 {
        shade = 1;
    }
    if ((side.0 - 3.7) / 1.9).hypot((y + 3.5) / 0.95) < 1.0 {
        shade = if x < 0.0 { 5 } else { 4 };
    }
    if disc((x, y), (3.9, -3.5), 0.85).min(disc((x, y), (-3.4, -3.5), 0.85)) < 0.0 {
        shade = 0;
    }
    if segment(side, (1.3, -4.9), (6.3, -6.2)) < 0.72 {
        shade = 1;
    }
    // A straight nose with its shadow on the far side.
    let nose = polygon(p, &[(0.7, -3.6), (2.6, 0.9), (1.9, 1.9), (0.5, 1.7)]);
    if nose < 0.0 {
        shade = 2;
    }
    if segment(p, (0.0, -3.4), (-0.3, 0.6)) < 0.48 {
        shade = 5;
    }
    if segment(p, (-1.5, 1.9), (1.7, 2.1)) < 0.42 {
        shade = 1;
    }
    shade
}

/// Flat shading for a head and shoulders, from 0 (dark) to 5 (bright).
fn portrait(p: Point, colonel: bool) -> usize {
    let (x, y) = p;
    // Light falls off the wall behind them in two soft steps.
    let wall = (x + 7.0).hypot(y + 6.0);
    let mut shade = usize::from(wall < 21.0);
    let chest = polygon(
        p,
        &[
            (-17.8, 24.0),
            (-16.4, 15.4),
            (-11.0, 12.6),
            (-5.4, 10.2),
            (5.4, 10.2),
            (11.0, 12.6),
            (16.4, 15.4),
            (17.8, 24.0),
        ],
    );
    if !colonel {
        // Hair to the collar, and the tails of a headband behind it.
        let mane = spline(
            &[
                (-8.8, -9.0),
                (-5.0, -16.0),
                (2.4, -17.6),
                (8.8, -12.0),
                (9.8, 0.0),
                (11.4, 8.8),
                (6.8, 10.6),
                (-7.0, 10.6),
                (-10.8, 8.4),
                (-9.8, -1.0),
            ],
            4,
        );
        let tails = polygon(p, &[(8.0, -9.6), (17.0, -5.8), (15.6, -3.2), (8.0, -7.4)]).min(
            polygon(p, &[(8.0, -8.4), (15.4, 1.4), (12.6, 2.2), (8.0, -6.6)]),
        );
        if tails < 0.0 {
            shade = if y < -4.6 + (x - 8.0) * 0.3 { 5 } else { 3 };
        }
        if polygon(p, &mane) < 0.0 {
            let lock = (x * 1.15 + (y * 0.22).sin() * 1.4).sin();
            shade = if lock > 0.72 && x < 3.0 { 3 } else { 2 };
        }
    }
    if chest < 0.0 {
        shade = if x < -3.0 { 3 } else { 2 };
        if colonel {
            // A pressed collar, a dark tie, epaulettes and rows of ribbons.
            let lapel = segment((x.abs(), y), (5.6, 10.6), (1.6, 19.6));
            if segment((x.abs(), y), (4.6, 10.4), (0.6, 15.0)) < 1.5 {
                shade = 5;
            }
            if slab(p, (0.0, 19.0), (0.9 + (y - 13.0).max(0.0) * 0.10, 5.4), 0.2) < 0.0 {
                shade = 0;
            }
            if lapel < 0.5 && y > 12.4 {
                shade = 1;
            }
            if polygon(
                (x.abs(), y),
                &[(10.0, 12.6), (15.6, 14.6), (15.0, 16.6), (9.4, 14.6)],
            ) < 0.0
            {
                shade = 4;
            }
            for row in 0..2 {
                for column in 0..3 {
                    let at = (6.6 + column as f32 * 2.7, 18.4 + row as f32 * 2.1);
                    if slab(p, at, (1.15, 0.80), 0.0) < 0.0 {
                        shade = 5 - (row + column) % 3;
                    }
                }
            }
        } else {
            // A close suit: seams over the muscle, a harness and a high collar.
            let seam = segment((x.abs(), y), (4.0, 12.4), (11.0, 16.4)).min(segment(
                (x.abs(), y),
                (11.0, 16.4),
                (11.6, 24.0),
            ));
            if seam < 0.45 {
                shade = if x < 0.0 { 4 } else { 3 };
            }
            if segment((x.abs(), y), (8.6, 11.6), (6.2, 24.0)) < 1.35 {
                shade = 1;
            }
            if segment((x.abs(), y), (8.0, 18.4), (6.0, 18.4)) < 0.9 {
                shade = 4;
            }
        }
    }
    let neck = slab(p, (0.0, 8.8), (4.4, 4.0), 0.0);
    if neck < 0.0 {
        shade = if x < -2.2 { 3 } else { 1 };
    }
    if !colonel && slab(p, (0.0, 11.4), (5.4, 1.5), 0.4) < 0.0 {
        shade = if y < 10.9 { 4 } else { 2 };
    }
    // Ears.
    let ear = ((x.abs() - 8.3) / 1.5).hypot((y + 2.4) / 2.7);
    if ear < 1.0 {
        shade = if ear < 0.5 || x > 0.0 { 2 } else { 4 };
    }
    let jaw = spline(
        &[
            (-7.6, -10.0),
            (0.0, -13.6),
            (7.6, -10.0),
            (8.0, -2.0),
            (7.0, 4.0),
            (3.0, 8.9),
            (-3.0, 8.9),
            (-7.0, 4.0),
            (-8.0, -2.0),
        ],
        4,
    );
    let face = polygon(p, &jaw);
    if face < 0.0 {
        let turn = 1.8 + (y * 0.33).sin() * 1.1;
        shade = features(p, face, turn);
        if colonel {
            // Years of worry, and a good moustache.
            if segment((x.abs(), y), (2.6, 2.0), (4.5, 4.9)) < 0.40 {
                shade = 2;
            }
            if segment(p, (-4.2, -7.6), (4.4, -7.8)) < 0.36 {
                shade = 3;
            }
            if polygon(
                (x.abs(), y),
                &[
                    (0.0, 2.3),
                    (2.6, 2.5),
                    (5.0, 4.4),
                    (4.3, 5.1),
                    (2.2, 4.2),
                    (0.0, 4.0),
                ],
            ) < 0.0
            {
                shade = 5;
            }
            if segment(p, (-2.2, 5.1), (2.2, 5.1)) < 0.45 {
                shade = 1;
            }
        } else {
            // A day's growth along the jaw, and a mouth set in it.
            let beard = y > 2.4 && (x.abs() > 3.4 || y > 5.4 || y < 3.5);
            if beard {
                shade = if x < turn - 2.0 { 3 } else { 2 };
            }
            if segment(p, (-2.7, 4.4), (2.7, 4.2)) < 0.48 {
                shade = 1;
            }
            if segment(p, (-1.3, 6.0), (1.5, 6.0)) < 0.36 {
                shade = 1;
            }
        }
    }
    if colonel {
        // Short grey hair under a beret pulled down to one side.
        if (x.abs() - 7.9).abs() < 0.9 && y > -9.0 && y < -4.2 {
            shade = if x < 0.0 { 5 } else { 3 };
        }
        let beret = spline(
            &[
                (-9.2, -8.8),
                (-9.8, -13.0),
                (-3.0, -17.4),
                (6.0, -17.2),
                (13.8, -12.6),
                (14.6, -7.6),
                (11.0, -6.8),
                (8.0, -8.8),
            ],
            4,
        );
        if polygon(p, &beret) < 0.0 {
            let fold = segment(p, (1.0, -15.8), (11.6, -10.0)) < 0.5;
            shade = if fold || y > -10.3 && x < 8.0 {
                1
            } else if x < -1.0 {
                3
            } else {
                2
            };
        }
        // Its badge, a small shield.
        let badge = polygon(
            p,
            &[
                (-7.0, -14.8),
                (-3.0, -14.8),
                (-3.2, -12.0),
                (-5.0, -10.4),
                (-6.8, -12.0),
            ],
        );
        if badge < 0.0 {
            shade = if disc(p, (-5.0, -13.2), 0.8) < 0.0 {
                1
            } else {
                5
            };
        }
    } else {
        if y < -9.0 && face < 0.0 {
            shade = 2;
        }
        // The headband, creased where it is pulled tight.
        if slab(p, (0.0, -8.5), (8.3, 1.75), 0.4) < 0.0 {
            let crease = segment(p, (3.4, -9.4), (8.0, -8.4)) < 0.36;
            shade = if crease {
                2
            } else if x > 3.4 {
                4
            } else {
                5
            };
        }
        for (at, tall, lean) in [
            (-6.6, 3.6, -1.4),
            (-3.4, 5.6, -0.8),
            (0.4, 6.2, 0.4),
            (3.9, 5.2, 1.0),
            (6.6, 3.4, 1.6),
        ] {
            let spike = polygon(
                p,
                &[
                    (at - 2.5, -10.1),
                    (at - 1.2 + lean, -11.2 - tall),
                    (at + 2.5, -10.1),
                    (at + 0.3, -9.2),
                ],
            );
            if spike < 0.0 {
                shade = if x < at - 0.3 { 3 } else { 2 };
            }
        }
    }
    shade
}

fn screen(p: Point, mood: usize) -> Rgb {
    let shades = &SHADES[mood];
    let mut shade = 0;
    for (side, x) in FRAMES.into_iter().enumerate() {
        let q = (p.0 - x, p.1 - LINE);
        let frame = slab(q, (0.0, 0.0), (18.0, 22.0), 1.0);
        if frame < 1.4 {
            shade = 3;
        }
        if frame < 0.4 {
            shade = 0;
        }
        if frame < 0.0 {
            shade = portrait((q.0 * 0.96, q.1 * 0.96 - 0.6), side == 1);
        }
    }
    // The set between them: a bezel with cut corners and a window for the dial.
    let body = slab(p, (0.0, LINE), (25.0, 22.0), 1.0);
    let corner = p.0.abs() + (p.1 - LINE).abs() * 1.0 - 41.0;
    let body = body.max(corner);
    if body < 1.4 {
        shade = 2;
    }
    if body < 0.4 {
        shade = 1;
    }
    if slab(p, (0.0, 0.0), (21.0, 7.6), 0.6) < 0.8 {
        shade = 3;
    }
    if slab(p, (0.0, 0.0), (21.0, 7.6), 0.6) < 0.0 {
        shade = 0;
    }
    // Keys to step through the channels.
    let key = polygon((p.0.abs(), p.1), &[(11.4, 9.6), (11.4, 13.0), (15.4, 11.3)]);
    if key < 0.0 {
        shade = 4;
    }
    // A rule under everything for the voice trace to run along.
    if (p.1 - 20.0).abs() < 0.35 && p.0.abs() < 69.0 {
        shade = 2;
    }
    hex(shades[shade])
}

/// Seven-segment digits, leaning a little, the way a good display does.
fn digits(text: &[u8], p: Point, size: f32) -> f32 {
    const LIT: [u8; 10] = [
        0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111,
        0b1111111, 0b1101111,
    ];
    let mut nearest = f32::MAX;
    let (w, h) = (size * 0.56, size);
    let p = (p.0 + p.1 * 0.09, p.1);
    let mut x = 0.0;
    for &ch in text {
        if ch == b'.' {
            nearest = nearest.min(slab(p, (x + size * 0.02, h * 0.5), (0.75, 0.75), 0.0));
            x += size * 0.20;
            continue;
        }
        let (l, r, m) = (x + 1.0, x + w - 1.0, x + w * 0.5);
        let parts = [
            ((l, -h * 0.5), (r, -h * 0.5)),
            ((x + w, -h * 0.5 + 1.0), (x + w, -1.0)),
            ((x + w, 1.0), (x + w, h * 0.5 - 1.0)),
            ((l, h * 0.5), (r, h * 0.5)),
            ((x, 1.0), (x, h * 0.5 - 1.0)),
            ((x, -h * 0.5 + 1.0), (x, -1.0)),
            ((l, 0.0), (r, 0.0)),
        ];
        if (p.0 - m).abs() < w + 2.0 {
            for (i, (a, b)) in parts.into_iter().enumerate() {
                if LIT[usize::from(ch - b'0')] >> i & 1 == 1 {
                    nearest = nearest.min(segment(p, a, b) - 0.72);
                }
            }
        }
        x += w + size * 0.24;
    }
    nearest
}

impl Codec {
    pub fn new(scheme: &Scheme) -> Self {
        Self {
            screens: std::array::from_fn(|_| Picture::flat(scheme)),
            tuned: HOME,
            held: None,
            still: 0.0,
            level: 0.0,
            wave: [0.0; 24],
            alarm: None,
        }
    }

    fn portrait_static(&self, f: &mut Frame, view: &View, lost: f32, mood: usize, time: f32) {
        const GRAIN: [char; 8] = ['▘', '▝', '▖', '▗', '▚', '▞', '▀', '▄'];
        let roll = (time * 24.0) as u32;
        for x in FRAMES {
            let (x0, x1) = (view.col(x - 17.6) as i32, view.col(x + 17.6) as i32);
            let (y0, y1) = (
                view.row(LINE - 21.6).ceil() as i32,
                view.row(LINE + 21.6) as i32,
            );
            for row in y0..y1 {
                let band = hash(row as u32 ^ roll << 8) % 100;
                if band as f32 > lost * 130.0 {
                    continue;
                }
                for col in x0..x1 {
                    let key = hash((col * 73 + row * 1009) as u32 ^ roll << 14);
                    f.set(
                        col,
                        row,
                        Cell {
                            glyph: if key % 3 == 0 {
                                ' '
                            } else {
                                GRAIN[key as usize >> 3 & 7]
                            },
                            ink: tone(mood, 0.62),
                            paper: tone(mood, 0.12),
                        },
                    );
                }
            }
        }
    }
}

impl Piece for Codec {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let view = View::of(f);
        if ctx.click.is_some() {
            self.alarm = Some(0.0);
        }
        self.alarm = self.alarm.map(|age| age + ctx.dt).filter(|age| *age < 7.0);
        let mood = if self.alarm.is_some() { ALARM } else { CALM };
        for (mood, picture) in self.screens.iter_mut().enumerate() {
            picture.prepare(&view, |p| screen(p, mood));
        }
        self.screens[mood].show(f, &view, |p| screen(p, mood));

        // Moving across the set turns the dial. Once you let it be, or the alarm
        // takes over, it finds the channel again.
        self.still = if ctx.mouse == self.held {
            self.still + ctx.dt
        } else {
            0.0
        };
        self.held = ctx.mouse;
        let touched = ctx
            .mouse
            .filter(|_| self.still < 1.6 && self.alarm.is_none());
        let aim = touched.map_or(HOME, |at| {
            140.0 + (view.cell(at).0 + 75.0).clamp(0.0, 149.0) / 75.0
        });
        self.tuned = ease(
            self.tuned,
            aim,
            if touched.is_some() { 7.0 } else { 4.0 },
            ctx.dt,
        );
        let signal = (-((self.tuned - HOME) / 0.14).powi(2)).exp();

        // They take turns talking, in words with gaps between them.
        let t = ctx.time;
        let words = (t * 6.1).sin() * (t * 2.3 + 1.0).sin() * (t * 0.9).cos();
        let speech = smooth(0.02, 0.5, words.abs()) * smooth(-0.35, 0.1, (t * 0.9).sin());
        let voice = (speech * 0.55).max(ctx.audio.energy * 1.1) * signal;
        self.level = ease(
            self.level,
            voice,
            if voice > self.level { 26.0 } else { 9.0 },
            ctx.dt,
        );
        let talking = usize::from((t / 5.2) as i32 % 2 == 1);
        for (i, held) in self.wave.iter_mut().enumerate() {
            let heard = ctx.audio.bands[i * 2 + 2]
                .max(self.level * (0.5 + 0.5 * (t * 9.0 + i as f32 * 1.7).sin()));
            *held = ease(*held, heard, 14.0, ctx.dt);
        }

        let mouth = (FRAMES[talking], LINE + 5.4);
        let open = self.level * 2.2;
        if open > 0.25 {
            let area = (mouth.0 - 5.0, mouth.1 - 4.0, mouth.0 + 5.0, mouth.1 + 4.0);
            let gap = |p: Point| ((p.0 - mouth.0) / 2.3).hypot((p.1 - mouth.1) / open) - 1.0;
            stamp(f, &view, area, gap, |_| tone(mood, 0.10));
        }
        // They blink, each in their own time.
        for (who, x) in FRAMES.into_iter().enumerate() {
            let beat = (t * (0.23 + who as f32 * 0.04) + who as f32 * 0.37).fract();
            if beat < 0.03 {
                for side in [-3.9, 3.9] {
                    let lid = |p: Point| slab(p, (x + side, LINE - 3.0), (2.0, 1.0), 0.3);
                    let area = (x + side - 3.0, LINE - 5.0, x + side + 3.0, LINE - 1.0);
                    let light = if side < 0.0 { 1.0 } else { 0.62 };
                    stamp(f, &view, area, lid, |_| tone(mood, light));
                }
            }
        }
        if signal < 0.9 {
            self.portrait_static(f, &view, 1.0 - signal, mood, t);
        }

        // A fan of bars over the dial shows how loud the line is.
        let lit = (self.level * 11.0 + signal * 2.0 + (t * 1.9).sin() * 0.5) as i32;
        for i in 0..8 {
            let y = -12.4 - i as f32 * 2.0;
            let wide = 5.0 + i as f32 * 1.55;
            let bar = |p: Point| slab(p, (0.0, y), (wide, 0.62), 0.0);
            let light = if i < lit { 0.95 } else { 0.24 };
            stamp(f, &view, (-20.0, y - 1.5, 20.0, y + 1.5), bar, |_| {
                tone(mood, light)
            });
        }

        let text = if let Some(age) = self.alarm {
            format!(
                "{:05.2}",
                (99.99 * (1.0 - (age - 0.7).max(0.0) / 6.3)).max(0.0)
            )
        } else {
            format!("{:06.2}", self.tuned)
        };
        let size = 9.6;
        if size * view.unit < 4.8 {
            // Too few pixels to build figures from, so write them.
            let (x, y) = (view.col(0.0), view.row(0.0) as i32);
            let width = text.len() as i32;
            let x = (x - width as f32 * 0.5).round() as i32;
            f.caption(x, y, &text, width, tone(mood + 2, 0.9), ctx.config.ascii);
        } else {
            let wide = text
                .bytes()
                .map(|ch| if ch == b'.' { 0.20 } else { 0.80 })
                .sum::<f32>()
                * size
                - 2.3;
            let face = |p: Point| digits(text.as_bytes(), (p.0 + wide * 0.5 + 1.4, p.1), size);
            stamp(f, &view, (-22.0, -7.0, 22.0, 7.0), face, |_| {
                tone(mood + 2, 0.35)
            });
        }

        if view.unit > 0.8 {
            let (x, y) = (view.col(0.0) as i32 - 1, view.row(11.3) as i32);
            f.caption(x, y, "PTT", 3, tone(mood, 0.9), ctx.config.ascii);
        }

        // The trace. It is never quite flat while the line is open.
        let count = self.wave.len() as f32;
        // It stops short of the clock.
        let (from, to) = (-69.0, 31.0);
        let trace = |x: f32| {
            let along = ((x - from) / (to - from)).clamp(0.0, 1.0);
            let at = (along * 2.0 - 1.0).abs() * (count - 1.01);
            let (i, part) = (at as usize, at.fract());
            let level = self.wave[i] + (self.wave[i + 1] - self.wave[i]) * part;
            let carrier = (x * 0.86 + t * 13.0).sin() * 0.62 + (x * 1.9 - t * 21.0).sin() * 0.38;
            28.5 + carrier * (0.35 + level * 8.0) * (1.0 - (along * 2.0 - 1.0).powi(4))
        };
        let ink = tone(mood, 0.9);
        for col in view.col(from) as i32..view.col(to) as i32 {
            let x = view.local(col as f32 + 0.5, 0.0).0;
            let (a, b) = (trace(x - 0.5), trace(x + 0.5));
            let (top, bottom) = (a.min(b) - 0.42, a.max(b) + 0.42);
            strata(f, col, &[(view.row(top), ink), (view.row(bottom), INK)]);
        }

        if let Some(age) = self.alarm.filter(|age| *age < 1.15) {
            // It drops in, overshoots, and holds.
            let pop = 1.0 + 0.55 * (-age * 11.0).exp() * (age * 26.0).cos();
            let mark = |p: Point| {
                let q = (p.0 / pop, (p.1 - LINE) / pop);
                let bar = polygon(q, &[(-4.4, -19.0), (4.4, -19.0), (2.5, 6.0), (-2.5, 6.0)]);
                bar.min(slab(q, (0.0, 12.6), (3.1, 3.1), 0.6))
            };
            let area = (-16.0, -40.0, 16.0, 26.0);
            stamp(f, &view, area, |p| mark(p) - 1.5, |_| tone(ALARM, 0.0));
            stamp(f, &view, area, mark, |_| tone(ALARM + 2, 1.0));
        }
    }
}
