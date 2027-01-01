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

/// Flat shading for a head and shoulders, from 1 (dark) to 5 (bright).
fn portrait(p: Point, colonel: bool) -> usize {
    let mut shade = 1;
    let chest = polygon(
        p,
        &[
            (-17.0, 24.0),
            (-15.0, 14.5),
            (-6.0, 10.5),
            (6.0, 10.5),
            (15.0, 14.5),
            (17.0, 24.0),
        ],
    );
    if !colonel {
        // Hair to the collar, and the tails of a headband behind it.
        let mane = spline(
            &[
                (-8.6, -9.0),
                (-4.0, -16.4),
                (3.0, -17.0),
                (8.8, -11.0),
                (9.6, 0.0),
                (11.6, 8.6),
                (5.0, 9.6),
                (-6.0, 9.6),
                (-10.6, 8.0),
                (-9.4, -1.0),
            ],
            4,
        );
        let tails = segment(p, (8.0, -8.6), (15.4, -4.0)).min(segment(p, (8.0, -8.0), (14.0, 1.0)));
        if tails < 1.0 {
            shade = 4;
        }
        if polygon(p, &mane) < 0.0 {
            shade = 2;
        }
    }
    if chest < 0.0 {
        shade = if p.0 < -2.0 { 3 } else { 2 };
        if colonel {
            // A pressed collar and a row of ribbons.
            let collar =
                segment(p, (-5.5, 11.0), (0.0, 17.5)).min(segment(p, (5.5, 11.0), (0.0, 17.5)));
            if collar < 1.1 {
                shade = 4;
            }
            if slab(p, (8.4, 18.6), (3.6, 1.2), 0.0) < 0.0 {
                shade = 5;
            }
        } else if segment(p, (-12.0, 13.0), (-9.0, 24.0)).min(segment(p, (12.0, 13.0), (9.0, 24.0)))
            < 1.3
        {
            shade = 1;
        }
    }
    let neck = slab(p, (0.0, 8.6), (4.2, 4.6), 0.0);
    if neck < 0.0 {
        shade = 2;
    }
    let jaw = spline(
        &[
            (-7.4, -10.0),
            (0.0, -13.6),
            (7.4, -10.0),
            (7.8, -2.0),
            (6.4, 4.4),
            (2.6, 8.4),
            (-2.6, 8.4),
            (-6.4, 4.4),
            (-7.8, -2.0),
        ],
        4,
    );
    if polygon(p, &jaw) < 0.0 {
        // Lit from the left. The far side of the nose and cheek fall away.
        let turn = 1.6 + (p.1 * 0.33).sin() * 1.3;
        shade = if p.0 < turn { 4 } else { 3 };
        if p.0 > 5.0 && p.1 > -4.0 {
            shade = 2;
        }
        if (p.0.abs() - 3.7).abs() < 2.1 && (p.1 + 3.5).abs() < 0.75 {
            shade = 1;
        }
        if segment((p.0.abs(), p.1), (1.5, -5.0), (6.0, -5.9)) < 0.6 {
            shade = 1;
        }
        if segment(p, (1.0, -2.6), (1.5, 1.0)) < 0.45 {
            shade = 2;
        }
        // Stubble, or a good moustache.
        if colonel {
            if segment((p.0.abs(), p.1), (0.4, 2.3), (4.2, 3.5)) < 1.0 {
                shade = 5;
            }
        } else {
            // A day's growth along the jaw, and a mouth set in it.
            let beard = p.1 > 1.9 + p.0.abs() * -0.10;
            if beard {
                shade = if p.0 < turn { 3 } else { 2 };
            }
            if segment(p, (-2.5, 4.3), (2.5, 4.1)) < 0.5 {
                shade = 1;
            }
        }
    }
    if colonel {
        let beret = spline(
            &[
                (-9.0, -8.6),
                (-9.6, -12.4),
                (-3.0, -16.6),
                (6.0, -16.4),
                (12.8, -12.0),
                (12.4, -8.0),
                (7.6, -8.8),
            ],
            4,
        );
        if polygon(p, &beret) < 0.0 {
            shade = if p.1 > -10.4 && p.0 < 8.0 {
                1
            } else if p.0 < 0.0 {
                3
            } else {
                2
            };
        }
        if disc(p, (-4.6, -12.6), 1.5) < 0.0 {
            shade = 5;
        }
    } else {
        if p.1 < -9.0 && shade > 2 && p.0 < 9.0 {
            shade = 2;
        }
        if slab(p, (0.0, -8.4), (8.0, 1.7), 0.4) < 0.0 {
            shade = 5;
        }
        for (x, tall) in [(-6.0, 4.0), (-2.6, 5.4), (1.4, 5.0), (5.0, 3.6)] {
            if polygon(
                p,
                &[(x - 2.6, -9.6), (x + 0.8, -10.0 - tall), (x + 2.8, -9.6)],
            ) < 0.0
            {
                shade = if p.0 < x + 0.2 { 3 } else { 2 };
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
            let heard = ctx.audio.bands[i + 2]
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
