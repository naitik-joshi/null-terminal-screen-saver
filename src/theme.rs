use std::{env, io::Write as _};

use crossterm::style::Color;

use crate::config::{Mode, Palette, SpectrumColor, SpectrumPalette};

mod catppuccin;

/// A colour slot. Slots resolve to real colours through the active [`Colors`].
pub type Ink = u16;

/// Steps from the backdrop to a full tone.
pub const RAMP: usize = 24;
/// Five tones shared by text, overlays and the original scenes.
const BASE_LANES: usize = 5;
/// Sixteen more that belong to whichever scene is on screen.
pub const SCENE_LANES: usize = 16;
const LANES: usize = BASE_LANES + SCENE_LANES;
const LEVELS: usize = RAMP * LANES;
const FIRST_SCENE: usize = 1 + BASE_LANES * RAMP;
const SCENE_LEVELS: usize = SCENE_LANES * RAMP;
/// Distinct shades [`flow`] uses. Neighbouring cells share a shade, which keeps
/// runs long and the byte stream short.
const FLOW_STEPS: f32 = 48.0;

/// Nothing painted: the terminal background shows through.
pub const INK: Ink = 0;
/// The background colour, usable as a foreground to carve shapes out of a tone.
pub const VOID: Ink = LEVELS as Ink + 1;
const SLOTS: usize = LEVELS + 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    TrueColor,
    Indexed,
    Basic,
    Plain,
}

impl ColorMode {
    pub fn detect(ascii: bool) -> Self {
        let term = env::var("TERM").unwrap_or_default();
        let color = env::var("COLORTERM").unwrap_or_default();
        if env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) || term == "dumb" {
            Self::Plain
        } else if ascii {
            Self::Basic
        } else if matches!(color.as_str(), "truecolor" | "24bit")
            || env::var_os("WT_SESSION").is_some()
            || term.contains("direct")
        {
            Self::TrueColor
        } else if term.contains("256color") || term == "xterm-kitty" {
            Self::Indexed
        } else {
            Self::Basic
        }
    }
}

pub type Rgb = (u8, u8, u8);
pub const DARK: Rgb = (7, 10, 14);

/// A base tone at a brightness from 0 to 1.
pub fn shade(lane: usize, light: f32) -> Ink {
    step_of(lane.min(BASE_LANES - 1), light)
}

/// One of the scene's own sixteen tones at a brightness from 0 to 1.
pub fn tone(lane: usize, light: f32) -> Ink {
    step_of(BASE_LANES + lane.min(SCENE_LANES - 1), light)
}

fn step_of(lane: usize, light: f32) -> Ink {
    (1 + lane * RAMP + (light.clamp(0.0, 1.0) * (RAMP - 1) as f32).round() as usize) as Ink
}

/// Hues Spectrum blends between, and the brightness steps each of them has.
const HUES: usize = 24;
const HUE_STEPS: usize = SCENE_LEVELS / HUES;

/// A place on the scene's hue circle, from 0 to 1, at a brightness.
pub fn hue(position: f32, light: f32) -> Ink {
    let hue = (position.clamp(0.0, 1.0) * (HUES - 1) as f32).round() as usize;
    let level = (light.clamp(0.0, 1.0) * (HUE_STEPS - 1) as f32).round() as usize;
    (FIRST_SCENE + hue * HUE_STEPS + level) as Ink
}

/// A position along the scene's continuous gradient. Zero is the backdrop.
pub fn flow(position: f32) -> Ink {
    let step = (position.clamp(0.0, 1.0) * FLOW_STEPS).round();
    if step < 1.0 {
        INK
    } else {
        FIRST_SCENE as Ink + (step * (SCENE_LEVELS - 1) as f32 / FLOW_STEPS) as Ink
    }
}

/// Rough brightness of a slot, for ASCII art and glyph weight.
pub fn light_of(ink: Ink) -> f32 {
    if ink == INK || ink == VOID {
        0.0
    } else {
        (usize::from(ink - 1) % RAMP + 1) as f32 / RAMP as f32
    }
}

/// What a scene paints with, before the terminal's colour depth is applied.
#[derive(Clone)]
pub struct Scheme {
    pub backdrop: Rgb,
    pub base: [Rgb; BASE_LANES],
    basic: [Color; BASE_LANES],
    scene: Box<[Rgb; SCENE_LEVELS]>,
    light: bool,
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    (channel(a.0, b.0), channel(a.1, b.1), channel(a.2, b.2))
}

impl Scheme {
    /// Sixteen independent ramps, each running from a shadow to a light.
    pub fn ramps(backdrop: Rgb, base: [Rgb; BASE_LANES], ramps: [(Rgb, Rgb); SCENE_LANES]) -> Self {
        Self {
            backdrop,
            base,
            basic: base.map(basic_color),
            scene: Box::new(std::array::from_fn(|i| {
                let (low, high) = ramps[i / RAMP];
                mix(low, high, (i % RAMP) as f32 / (RAMP - 1) as f32)
            })),
            light: false,
        }
    }

    /// Replace the scene tones with separate ramps, shadow first.
    fn lanes(mut self, ramps: &[(Rgb, Rgb)]) -> Self {
        self.scene = Box::new(std::array::from_fn(|i| {
            let (low, high) = ramps[(i / RAMP).min(ramps.len() - 1)];
            mix(low, high, (i % RAMP) as f32 / (RAMP - 1) as f32)
        }));
        self
    }

    /// A palette of a scene's own, written as hex. The last ramp fills the rest.
    pub fn custom(backdrop: u32, base: [u32; BASE_LANES], ramps: &[(u32, u32)]) -> Self {
        let rgb = |hex: u32| ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        Self::ramps(
            rgb(backdrop),
            base.map(rgb),
            std::array::from_fn(|i| {
                let (low, high) = ramps[i.min(ramps.len() - 1)];
                (rgb(low), rgb(high))
            }),
        )
    }

    /// The true colour of every slot, in slot order.
    pub fn slots(&self) -> Vec<Rgb> {
        let base = self.base.iter().flat_map(|&tone| {
            (0..RAMP).map(move |level| mix(self.backdrop, tone, lift(level as f32)))
        });
        std::iter::once(self.backdrop)
            .chain(base)
            .chain(self.scene.iter().copied())
            .chain([self.backdrop])
            .collect()
    }

    /// Replace the scene tones with one smooth gradient through these stops.
    fn gradient(mut self, stops: &[(f32, Rgb)]) -> Self {
        self.scene = Box::new(std::array::from_fn(|i| {
            sample(stops, i as f32 / (SCENE_LEVELS - 1) as f32)
        }));
        self
    }

    /// Replace the scene tones with hues that blend from one stop to the next.
    fn hues(mut self, stops: &[Rgb]) -> Self {
        let stops: Vec<_> = stops
            .iter()
            .enumerate()
            .map(|(i, &rgb)| (i as f32 / (stops.len() - 1).max(1) as f32, rgb))
            .collect();
        let backdrop = self.backdrop;
        self.scene = Box::new(std::array::from_fn(|i| {
            let hue = sample(&stops, (i / HUE_STEPS) as f32 / (HUES - 1) as f32);
            let level = (i % HUE_STEPS) as f32 * (RAMP - 1) as f32 / (HUE_STEPS - 1) as f32;
            mix(backdrop, hue, lift(level))
        }));
        self
    }
}

fn lift(level: f32) -> f32 {
    ((level + 1.5) / (RAMP as f32 + 0.5)).powf(1.25)
}

fn sample(stops: &[(f32, Rgb)], at: f32) -> Rgb {
    let next = stops
        .iter()
        .position(|&(stop, _)| stop >= at)
        .unwrap_or(stops.len() - 1);
    let (to, b) = stops[next];
    let (from, a) = stops[next.saturating_sub(1)];
    mix(
        a,
        b,
        if to > from {
            (at - from) / (to - from)
        } else {
            1.0
        },
    )
}

pub struct Colors {
    keys: [Ink; SLOTS],
    foreground: Vec<Vec<u8>>,
    papers: Vec<Vec<u8>>,
    /// Pairs of slots too similar to be worth repainting one as the other.
    alike: Vec<u64>,
    /// Pairs close enough that the change can wait a frame or two.
    faint: Vec<u64>,
    /// How bright each slot is.
    luma: Vec<u32>,
    pub background: Vec<u8>,
}

pub fn spectrum_accents(colors: SpectrumColor, preset: SpectrumPalette) -> Option<Palette> {
    if colors == SpectrumColor::Global {
        return None;
    }
    match preset {
        SpectrumPalette::Global if colors == SpectrumColor::Rainbow => Some(Palette::Rgb),
        SpectrumPalette::Global => None,
        SpectrumPalette::Catppuccin => Some(Palette::MochaDark),
        SpectrumPalette::Cool => Some(Palette::Glacier),
        SpectrumPalette::Warm => Some(Palette::Ember),
        SpectrumPalette::Mono => Some(Palette::Mono),
    }
}

fn swatches(
    palette: Palette,
    scene: Option<Mode>,
) -> (Rgb, [Rgb; BASE_LANES], [Color; BASE_LANES]) {
    let mut backdrop = DARK;
    let (tones, basic) = match palette {
        Palette::Acid if scene == Some(Mode::Orbit) => (
            [
                (255, 201, 89),
                (102, 230, 188),
                (248, 147, 112),
                (115, 162, 250),
                (255, 246, 210),
            ],
            [
                Color::Yellow,
                Color::Cyan,
                Color::Red,
                Color::Blue,
                Color::White,
            ],
        ),
        Palette::Acid if scene == Some(Mode::Singularity) => (
            [
                (255, 185, 86),
                (112, 230, 205),
                (249, 103, 112),
                (109, 149, 226),
                (255, 242, 205),
            ],
            [
                Color::Yellow,
                Color::Cyan,
                Color::Red,
                Color::Blue,
                Color::White,
            ],
        ),
        Palette::Acid => (
            [
                (216, 255, 70),
                (96, 240, 199),
                (255, 94, 174),
                (106, 160, 255),
                (239, 250, 227),
            ],
            [
                Color::Yellow,
                Color::Cyan,
                Color::Magenta,
                Color::Blue,
                Color::White,
            ],
        ),
        Palette::Matrix => (
            [
                (113, 255, 123),
                (43, 202, 119),
                (174, 255, 78),
                (74, 210, 184),
                (229, 255, 230),
            ],
            [
                Color::Green,
                Color::Green,
                Color::Yellow,
                Color::Cyan,
                Color::White,
            ],
        ),
        // Fire has to get brighter all the way down.
        Palette::Mono if scene == Some(Mode::Inferno) => (
            [
                (190, 194, 203),
                (148, 153, 166),
                (128, 133, 147),
                (226, 228, 233),
                (255, 255, 255),
            ],
            [
                Color::Grey,
                Color::Grey,
                Color::Grey,
                Color::White,
                Color::White,
            ],
        ),
        Palette::Mono => (
            [
                (222, 224, 228),
                (184, 188, 198),
                (248, 248, 250),
                (153, 161, 177),
                (255, 255, 255),
            ],
            [
                Color::Grey,
                Color::Grey,
                Color::White,
                Color::Grey,
                Color::White,
            ],
        ),
        Palette::Amber => (
            [
                (255, 182, 67),
                (248, 118, 48),
                (255, 80, 66),
                (253, 222, 114),
                (255, 245, 206),
            ],
            [
                Color::Yellow,
                Color::Red,
                Color::Red,
                Color::Yellow,
                Color::White,
            ],
        ),
        Palette::Cyberpunk => (
            [
                (254, 61, 170),
                (42, 238, 240),
                (255, 225, 82),
                (130, 97, 255),
                (252, 228, 254),
            ],
            [
                Color::Magenta,
                Color::Cyan,
                Color::Yellow,
                Color::Blue,
                Color::White,
            ],
        ),
        Palette::Purple => (
            [
                (192, 117, 255),
                (139, 148, 255),
                (255, 111, 219),
                (94, 214, 255),
                (248, 231, 255),
            ],
            [
                Color::Magenta,
                Color::Blue,
                Color::Magenta,
                Color::Cyan,
                Color::White,
            ],
        ),
        Palette::Ice => (
            [
                (126, 229, 255),
                (75, 159, 255),
                (129, 249, 231),
                (155, 159, 255),
                (228, 249, 255),
            ],
            [
                Color::Cyan,
                Color::Blue,
                Color::Cyan,
                Color::Blue,
                Color::White,
            ],
        ),
        Palette::Rgb => (
            [
                (255, 84, 94),
                (255, 204, 56),
                (109, 255, 126),
                (68, 215, 255),
                (202, 119, 255),
            ],
            [
                Color::Red,
                Color::Yellow,
                Color::Green,
                Color::Cyan,
                Color::Magenta,
            ],
        ),
        Palette::Ember => {
            backdrop = (15, 9, 12);
            let tones = match scene {
                Some(Mode::Rain) => [
                    (244, 155, 61),
                    (191, 79, 48),
                    (252, 219, 129),
                    (128, 54, 67),
                    (255, 238, 192),
                ],
                Some(Mode::Galaxy) => [
                    (255, 198, 115),
                    (236, 125, 90),
                    (211, 67, 88),
                    (161, 87, 133),
                    (255, 232, 200),
                ],
                _ => [
                    (255, 176, 74),
                    (238, 105, 53),
                    (223, 63, 64),
                    (250, 214, 120),
                    (255, 240, 197),
                ],
            };
            (
                tones,
                [
                    Color::Yellow,
                    Color::Red,
                    Color::Red,
                    Color::Yellow,
                    Color::White,
                ],
            )
        }
        Palette::Glacier => {
            backdrop = (6, 12, 22);
            let tones = match scene {
                Some(Mode::Inferno) => [
                    (97, 180, 253),
                    (81, 109, 236),
                    (112, 93, 216),
                    (122, 241, 247),
                    (219, 252, 255),
                ],
                Some(Mode::Galaxy) => [
                    (120, 210, 244),
                    (98, 153, 252),
                    (168, 129, 237),
                    (112, 111, 210),
                    (231, 248, 255),
                ],
                _ => [
                    (111, 215, 254),
                    (82, 160, 251),
                    (109, 240, 224),
                    (142, 146, 248),
                    (224, 248, 255),
                ],
            };
            (
                tones,
                [
                    Color::Cyan,
                    Color::Blue,
                    Color::Cyan,
                    Color::Blue,
                    Color::White,
                ],
            )
        }
        Palette::Mocha
        | Palette::MochaDark
        | Palette::Macchiato
        | Palette::Frappe
        | Palette::Latte => {
            let (background, tones) = catppuccin::colors(palette, scene);
            backdrop = background;
            (
                tones,
                [
                    Color::Magenta,
                    Color::Cyan,
                    Color::Red,
                    Color::Blue,
                    Color::White,
                ],
            )
        }
    };
    (backdrop, tones, basic)
}

/// Colours for one of the original scenes under the chosen palette.
pub fn scheme(palette: Palette, scene: Mode, accents: Option<Palette>) -> Scheme {
    let (palette, tinted) = match (palette, scene) {
        (Palette::Acid, Mode::Inferno) => (Palette::Amber, None),
        (Palette::Acid, Mode::Orbit | Mode::Galaxy | Mode::Singularity) => (palette, Some(scene)),
        (Palette::Acid, _) => (palette, None),
        _ => (palette, Some(scene)),
    };
    let (backdrop, base, basic) = swatches(palette, tinted);
    let scheme = Scheme {
        backdrop,
        base,
        basic,
        scene: Box::new([backdrop; SCENE_LEVELS]),
        light: palette == Palette::Latte,
    };
    let [main, second, warm, cool, text] = base;
    match scene {
        Mode::Inferno => scheme.gradient(&[
            (0.0, backdrop),
            (0.16, mix(backdrop, warm, 0.24)),
            (0.34, mix(backdrop, mix(warm, main, 0.12), 0.58)),
            (0.54, mix(warm, main, 0.36)),
            (0.72, main),
            (0.88, cool),
            (1.0, mix(cool, text, 0.8)),
        ]),
        Mode::Galaxy => scheme.gradient(&[
            (0.0, backdrop),
            (0.22, mix(backdrop, cool, 0.34)),
            (0.46, mix(backdrop, second, 0.74)),
            (0.68, main),
            (0.86, mix(main, text, 0.55)),
            (1.0, text),
        ]),
        Mode::Singularity => scheme.gradient(&[
            (0.0, backdrop),
            (0.20, mix(backdrop, warm, 0.26)),
            (0.44, mix(mix(backdrop, warm, 0.62), second, 0.22)),
            (0.68, main),
            (0.88, mix(main, text, 0.62)),
            (1.0, text),
        ]),
        Mode::Dimension => scheme.gradient(&[
            (0.0, backdrop),
            (0.24, mix(backdrop, second, 0.36)),
            (0.50, second),
            (0.74, main),
            (1.0, text),
        ]),
        Mode::Spectrum => {
            let hues = accents.map_or(base, |accent| swatches(accent, Some(Mode::Spectrum)).1);
            scheme.hues(&hues)
        }
        // The sun's corona and face, then a pair of tones for each planet.
        Mode::Orbit => scheme.lanes(&[
            (backdrop, main),
            (mix(main, warm, 0.45), mix(main, text, 0.92)),
            (backdrop, second),
            (backdrop, mix(second, text, 0.6)),
            (backdrop, warm),
            (backdrop, mix(warm, text, 0.5)),
            (backdrop, cool),
            (backdrop, mix(cool, text, 0.55)),
            (backdrop, mix(main, warm, 0.5)),
            (backdrop, mix(main, text, 0.55)),
            (backdrop, text),
        ]),
        Mode::Identity => scheme.hues(&[text, main, second, cool, warm]),
        _ => scheme.hues(&base),
    }
}

impl Colors {
    pub fn new(scheme: &Scheme, mode: ColorMode) -> Self {
        let rgb = scheme.slots();
        let background = match mode {
            ColorMode::TrueColor => true_color(scheme.backdrop),
            ColorMode::Indexed => Color::AnsiValue(nearest(scheme.backdrop)),
            ColorMode::Basic if scheme.light => Color::Grey,
            ColorMode::Basic => Color::Black,
            ColorMode::Plain => Color::Reset,
        };
        let entries: Vec<Color> = (0..SLOTS)
            .map(|slot| match mode {
                ColorMode::Plain => Color::Reset,
                _ if slot == usize::from(INK) => Color::Reset,
                _ if slot == usize::from(VOID) => background,
                ColorMode::TrueColor => true_color(rgb[slot]),
                ColorMode::Indexed => Color::AnsiValue(nearest(rgb[slot])),
                ColorMode::Basic => {
                    let (lane, level) = ((slot - 1) / RAMP, (slot - 1) % RAMP);
                    let bright = scheme.basic.get(lane).copied();
                    match (bright, level) {
                        (Some(_), _) if scheme.light && lane == 4 => Color::Black,
                        (Some(color), _) if scheme.light => dim(color),
                        (Some(_), 0..8) => Color::DarkGrey,
                        (Some(color), 8..16) => dim(color),
                        (Some(color), _) => color,
                        (None, _) => shaded_basic(rgb[slot], scheme),
                    }
                }
            })
            .collect();
        let mut first = std::collections::HashMap::new();
        let keys = std::array::from_fn(|slot| {
            if slot == usize::from(INK) {
                INK
            } else {
                *first
                    .entry(format!("{:?}", entries[slot]))
                    .or_insert(slot as Ink)
            }
        });
        let unique = |slot: usize| usize::from(keys[slot]) == slot;
        let foreground = (0..SLOTS)
            .map(|slot| {
                if unique(slot) {
                    sgr(entries[slot], false)
                } else {
                    Vec::new()
                }
            })
            .collect();
        let papers = (0..SLOTS)
            .map(|slot| match slot {
                0 => sgr(background, true),
                _ if unique(slot) => sgr(entries[slot], true),
                _ => Vec::new(),
            })
            .collect();
        let mut alike = vec![0; (SLOTS * SLOTS).div_ceil(64)];
        let mut faint = alike.clone();
        for a in 0..SLOTS {
            for b in 0..SLOTS {
                let (same, close) = match mode {
                    ColorMode::TrueColor => {
                        let distance = apart(rgb[a], rgb[b]);
                        // Faint stars and haze must not vanish into the backdrop.
                        let empty = |slot| slot == usize::from(INK) || slot == usize::from(VOID);
                        let limit = if empty(a) || empty(b) { 9 } else { 19 };
                        (
                            distance < limit * limit && !tinted(rgb[a], rgb[b]),
                            distance < 64 * 64,
                        )
                    }
                    _ => (keys[a] == keys[b], keys[a] == keys[b]),
                };
                let bit = a * SLOTS + b;
                alike[bit / 64] |= u64::from(same) << (bit % 64);
                faint[bit / 64] |= u64::from(close) << (bit % 64);
            }
        }
        let luma = |&(r, g, b): &Rgb| u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b);
        Self {
            keys,
            foreground,
            papers,
            alike,
            faint,
            luma: rgb.iter().map(luma).collect(),
            background: sgr(background, true),
        }
    }

    pub fn key(&self, id: Ink) -> Ink {
        self.keys[usize::from(id)]
    }

    /// Whether this terminal can show colour behind a glyph at all.
    pub fn painted(&self) -> bool {
        !self.papers[1].is_empty()
    }

    pub fn darker(&self, a: Ink, b: Ink) -> bool {
        self.luma[usize::from(a)] < self.luma[usize::from(b)]
    }

    /// Whether repainting one slot as the other would go unnoticed.
    pub fn alike(&self, a: Ink, b: Ink) -> bool {
        let pair = usize::from(a) * SLOTS + usize::from(b);
        a == b || self.alike[pair / 64] >> (pair % 64) & 1 == 1
    }

    /// Whether the change is mild enough to wait for the row's next turn.
    pub fn faint(&self, a: Ink, b: Ink) -> bool {
        let pair = usize::from(a) * SLOTS + usize::from(b);
        a == b || self.faint[pair / 64] >> (pair % 64) & 1 == 1
    }

    pub fn paper(&self, key: Ink) -> &[u8] {
        &self.papers[usize::from(key)]
    }

    pub fn foreground(&self, key: Ink) -> &[u8] {
        &self.foreground[usize::from(key)]
    }
}

/// Whether two colours differ in tint and not only in light. In a dark room even
/// a small shift from grey to green shows once it covers an area.
fn tinted(a: Rgb, b: Rgb) -> bool {
    let (dr, dg, db) = (
        i32::from(a.0) - i32::from(b.0),
        i32::from(a.1) - i32::from(b.1),
        i32::from(a.2) - i32::from(b.2),
    );
    let light = (i32::from(a.0) + i32::from(a.1) + i32::from(a.2)) / 3;
    (dr - dg).abs().max((db - dg).abs()) > 5 + light / 12
}

/// Squared RGB distance, weighted for how the eye sees each channel. One step
/// of a dim ramp is about 15, one step of a bright ramp about 35.
fn apart(a: Rgb, b: Rgb) -> i32 {
    let red = (i32::from(a.0) + i32::from(b.0)) / 2;
    let (dr, dg, db) = (
        i32::from(a.0) - i32::from(b.0),
        i32::from(a.1) - i32::from(b.1),
        i32::from(a.2) - i32::from(b.2),
    );
    (((512 + red) * dr * dr) >> 8) + 4 * dg * dg + (((767 - red) * db * db) >> 8)
}

/// Turns any RGB value into the closest of the scene's own tones. Scenes can
/// blend light freely and still leave with a small, deliberate palette.
pub struct Mixer {
    nearest: Box<[Ink]>,
    exact: std::collections::HashMap<[u8; 3], Ink>,
}

impl Mixer {
    const SIDE: usize = 32;

    pub fn new(scheme: &Scheme) -> Self {
        let weigh = |rgb: Rgb| {
            [
                f32::from(rgb.0) * 0.95,
                f32::from(rgb.1) * 1.25,
                f32::from(rgb.2) * 0.80,
            ]
        };
        let lanes: Vec<_> = scheme
            .scene
            .as_chunks::<RAMP>()
            .0
            .iter()
            .map(|ramp| (weigh(ramp[0]), weigh(ramp[RAMP - 1])))
            .collect();
        let backdrop = weigh(scheme.backdrop);
        // Square-root spacing keeps precision in the shadows.
        let channel = |i: usize| ((i as f32 + 0.5) / Self::SIDE as f32).powi(2) * 255.0;
        let nearest = |i: usize| {
            let (r, g, b) = (i >> 10, i >> 5 & 31, i & 31);
            let want = [channel(r) * 0.95, channel(g) * 1.25, channel(b) * 0.80];
            let apart = |a: [f32; 3]| (0..3).map(|k| (a[k] - want[k]).powi(2)).sum::<f32>();
            let mut best = (apart(backdrop) * 0.7, INK);
            for (lane, &(low, high)) in lanes.iter().enumerate() {
                let length: f32 = (0..3).map(|k| (high[k] - low[k]).powi(2)).sum();
                let along: f32 = (0..3)
                    .map(|k| (high[k] - low[k]) * (want[k] - low[k]))
                    .sum();
                let level = (along / length.max(1.0) * (RAMP - 1) as f32)
                    .round()
                    .clamp(0.0, (RAMP - 1) as f32);
                let t = level / (RAMP - 1) as f32;
                let distance = apart(std::array::from_fn(|k| low[k] + (high[k] - low[k]) * t));
                if distance < best.0 {
                    best = (
                        distance,
                        (FIRST_SCENE + lane * RAMP + level as usize) as Ink,
                    );
                }
            }
            best.1
        };
        let tones = scheme.scene.iter().enumerate();
        Self {
            nearest: (0..Self::SIDE.pow(3)).map(nearest).collect(),
            exact: tones
                .map(|(i, &(r, g, b))| ([r, g, b], (FIRST_SCENE + i) as Ink))
                .collect(),
        }
    }

    /// The tone of exactly this colour if there is one, or else the closest.
    /// Slower, and for artwork where two ramps come near each other.
    pub fn exactly(&self, rgb: [f32; 3]) -> Ink {
        let bytes = rgb.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
        let found = self.exact.get(&bytes).copied();
        found.unwrap_or_else(|| self.ink(rgb))
    }

    /// Channels run from 0 to 1 and clip softly above that.
    pub fn ink(&self, rgb: [f32; 3]) -> Ink {
        let [r, g, b] =
            rgb.map(|v| (v.clamp(0.0, 1.0).sqrt() * (Self::SIDE as f32 - 0.01)) as usize);
        self.nearest[r << 10 | g << 5 | b]
    }
}

fn true_color((r, g, b): Rgb) -> Color {
    Color::Rgb { r, g, b }
}

fn basic_color(rgb: Rgb) -> Color {
    const CHOICES: [(Color, Rgb); 8] = [
        (Color::Red, (255, 90, 80)),
        (Color::Green, (90, 220, 110)),
        (Color::Yellow, (245, 205, 85)),
        (Color::Blue, (90, 140, 255)),
        (Color::Magenta, (235, 110, 220)),
        (Color::Cyan, (90, 220, 230)),
        (Color::Grey, (165, 165, 165)),
        (Color::White, (240, 240, 240)),
    ];
    let apart = |(r, g, b): Rgb| {
        (i32::from(rgb.0) - i32::from(r)).pow(2)
            + (i32::from(rgb.1) - i32::from(g)).pow(2)
            + (i32::from(rgb.2) - i32::from(b)).pow(2)
    };
    CHOICES
        .into_iter()
        .min_by_key(|&(_, rgb)| apart(rgb))
        .map_or(Color::Grey, |(color, _)| color)
}

fn shaded_basic(rgb: Rgb, scheme: &Scheme) -> Color {
    let peak = rgb.0.max(rgb.1).max(rgb.2);
    if scheme.light {
        return if peak < 110 {
            Color::Black
        } else {
            dim(basic_color(rgb))
        };
    }
    if peak < 78 {
        return Color::DarkGrey;
    }
    let scale = |v: u8| (u32::from(v) * 255 / u32::from(peak)) as u8;
    let color = basic_color((scale(rgb.0), scale(rgb.1), scale(rgb.2)));
    if peak < 160 { dim(color) } else { color }
}

fn sgr(color: Color, background: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    let channel = if background { 48 } else { 38 };
    match color {
        Color::Reset => {}
        Color::Rgb { r, g, b } => {
            let _ = write!(bytes, "\x1b[{channel};2;{r};{g};{b}m");
        }
        Color::AnsiValue(index) => {
            let _ = write!(bytes, "\x1b[{channel};5;{index}m");
        }
        color => {
            // SGR 30–37 and 90–97 also work on terminals without indexed colour.
            let code = match color {
                Color::Black => 30,
                Color::DarkRed => 31,
                Color::DarkGreen => 32,
                Color::DarkYellow => 33,
                Color::DarkBlue => 34,
                Color::DarkMagenta => 35,
                Color::DarkCyan => 36,
                Color::Grey => 37,
                Color::DarkGrey => 90,
                Color::Red => 91,
                Color::Green => 92,
                Color::Yellow => 93,
                Color::Blue => 94,
                Color::Magenta => 95,
                Color::Cyan => 96,
                Color::White => 97,
                _ => unreachable!("extended colors handled above"),
            } + if background { 10 } else { 0 };
            let _ = write!(bytes, "\x1b[{code}m");
        }
    }
    bytes
}

fn dim(color: Color) -> Color {
    match color {
        Color::Red => Color::DarkRed,
        Color::Green => Color::DarkGreen,
        Color::Yellow => Color::DarkYellow,
        Color::Blue => Color::DarkBlue,
        Color::Magenta => Color::DarkMagenta,
        Color::Cyan => Color::DarkCyan,
        _ => Color::Grey,
    }
}

fn nearest(rgb: Rgb) -> u8 {
    let distance = |(r, g, b): Rgb| {
        (i32::from(rgb.0) - i32::from(r)).pow(2)
            + (i32::from(rgb.1) - i32::from(g)).pow(2)
            + (i32::from(rgb.2) - i32::from(b)).pow(2)
    };
    let cube = [0, 95, 135, 175, 215, 255];
    let mut best = (i32::MAX, 16);
    for i in 16_u8..=255 {
        let color = if i < 232 {
            let index = (i - 16) as usize;
            (cube[index / 36], cube[index / 6 % 6], cube[index % 6])
        } else {
            let value = (i - 232) * 10 + 8;
            (value, value, value)
        };
        best = best.min((distance(color), i));
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acid(mode: ColorMode) -> Colors {
        Colors::new(&scheme(Palette::Acid, Mode::Rain, None), mode)
    }

    #[test]
    fn fallback_sequences_use_basic_ansi_codes() {
        let basic = acid(ColorMode::Basic);
        assert_eq!(basic.background, b"\x1b[40m");
        assert_eq!(basic.foreground(basic.key(shade(0, 1.0))), b"\x1b[93m");
        assert_eq!(basic.key(shade(0, 0.0)), basic.key(shade(3, 0.1)));
        let plain = acid(ColorMode::Plain);
        assert!(plain.background.is_empty());
        assert!(plain.foreground(plain.key(shade(0, 1.0))).is_empty());
    }

    #[test]
    fn only_faint_steps_are_treated_as_alike() {
        let colors = acid(ColorMode::TrueColor);
        assert!(colors.alike(shade(3, 0.10), shade(3, 0.14)));
        assert!(!colors.alike(shade(0, 0.9), shade(0, 1.0)));
        assert!(!colors.alike(shade(0, 0.5), shade(1, 0.5)));
        assert!(!colors.alike(INK, shade(0, 0.3)));
    }

    #[test]
    fn gradients_rise_from_the_backdrop_without_gaps() {
        assert_eq!(flow(0.0), INK);
        let scheme = scheme(Palette::MochaDark, Mode::Inferno, None);
        let bright = |ink: Ink| {
            let (r, g, b) = scheme.scene[usize::from(ink) - FIRST_SCENE];
            u32::from(r) + u32::from(g) + u32::from(b)
        };
        for step in 2..=48 {
            let at = |step: u32| bright(flow(step as f32 / 48.0));
            assert!(at(step).abs_diff(at(step - 1)) < 90);
        }
    }

    #[test]
    fn fire_gets_brighter_towards_its_heart() {
        for palette in [
            Palette::Acid,
            Palette::MochaDark,
            Palette::Ember,
            Palette::Mono,
        ] {
            let scheme = scheme(palette, Mode::Inferno, None);
            let mut last = 0.0;
            for step in 0..=12 {
                let (r, g, b) = scheme.scene[step * (SCENE_LEVELS - 1) / 12];
                let light = f32::from(r) * 0.3 + f32::from(g) * 0.59 + f32::from(b) * 0.11;
                assert!(light > last, "{palette:?} dims at step {step}");
                last = light;
            }
        }
    }

    #[test]
    fn mixed_light_lands_on_the_closest_scene_tone() {
        let scheme = scheme(Palette::Rgb, Mode::Orbit, None);
        let mixer = Mixer::new(&scheme);
        assert_eq!(mixer.ink([0.027, 0.039, 0.055]), INK);
        let ink = usize::from(mixer.ink([0.98, 0.33, 0.37])) - FIRST_SCENE;
        let (r, g, b) = scheme.scene[ink];
        assert!(r > 220 && g < 130 && b < 140, "{r} {g} {b}");
    }
}
