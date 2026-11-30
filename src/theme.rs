use std::{env, io::Write as _};

use crossterm::style::Color;

use crate::config::{Mode, Palette, SpectrumColor, SpectrumPalette};

mod catppuccin;

const RAMP: usize = 12;
const LANES: usize = 10;
const BASE_LANES: usize = 5;
const LEVELS: usize = RAMP * LANES;
pub const INK: u8 = 0;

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

type Rgb = (u8, u8, u8);
const DARK: Rgb = (7, 10, 14);

pub struct Colors {
    keys: [u8; LEVELS + 1],
    foreground: [Vec<u8>; LEVELS + 1],
    papers: [Vec<u8>; LEVELS + 1],
    pub background: Vec<u8>,
}

pub fn shade(lane: usize, light: f32) -> u8 {
    (1 + lane.min(LANES - 1) * RAMP + (light.clamp(0.0, 1.0) * (RAMP - 1) as f32).round() as usize)
        as u8
}

pub fn fade(color: u8, opacity: f32) -> u8 {
    if color == INK {
        return color;
    }
    let index = color as usize - 1;
    let value = ((index % RAMP + 1) as f32 * opacity) as usize;
    if value == 0 {
        INK
    } else {
        (index / RAMP * RAMP + value) as u8
    }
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

impl Colors {
    pub fn new(
        palette: Palette,
        mode: ColorMode,
        scene: Option<Mode>,
        accents: Option<Palette>,
    ) -> Self {
        let (backdrop, tones, basic) = swatches(palette, scene);
        let (_, spectrum, spectrum_basic) = accents.map_or((backdrop, tones, basic), |accent| {
            swatches(accent, Some(Mode::Spectrum))
        });
        let light = palette == Palette::Latte;
        let background = match mode {
            ColorMode::TrueColor => Color::Rgb {
                r: backdrop.0,
                g: backdrop.1,
                b: backdrop.2,
            },
            ColorMode::Indexed => Color::AnsiValue(nearest(backdrop)),
            ColorMode::Basic if light => Color::Grey,
            ColorMode::Basic => Color::Black,
            ColorMode::Plain => Color::Reset,
        };
        let mut entries = [Color::Reset; LEVELS + 1];
        for (lane, (tone, basic)) in tones
            .into_iter()
            .chain(spectrum)
            .zip(basic.into_iter().chain(spectrum_basic))
            .enumerate()
        {
            for level in 0..RAMP {
                let mix = (level as f32 + 1.5) / (RAMP as f32 + 0.5);
                let mix = mix.powf(1.25);
                let channel = |dark: u8, bright: u8| {
                    (dark as f32 + (bright as f32 - dark as f32) * mix).round() as u8
                };
                let (r, g, b) = (
                    channel(backdrop.0, tone.0),
                    channel(backdrop.1, tone.1),
                    channel(backdrop.2, tone.2),
                );
                entries[1 + lane * RAMP + level] = match mode {
                    ColorMode::TrueColor => Color::Rgb { r, g, b },
                    ColorMode::Indexed => Color::AnsiValue(nearest((r, g, b))),
                    ColorMode::Basic if light && lane % BASE_LANES == 4 => Color::Black,
                    ColorMode::Basic if light => dim(basic),
                    ColorMode::Basic if level < 4 => Color::DarkGrey,
                    ColorMode::Basic if level < 8 => dim(basic),
                    ColorMode::Basic => basic,
                    ColorMode::Plain => Color::Reset,
                };
            }
        }
        let keys = std::array::from_fn(|index| {
            entries
                .iter()
                .position(|&color| color == entries[index])
                .unwrap_or(index) as u8
        });
        let foreground = std::array::from_fn(|index| {
            if keys[index] as usize == index {
                sgr(entries[index], false)
            } else {
                Vec::new()
            }
        });
        let papers = std::array::from_fn(|index| {
            if index == 0 {
                sgr(background, true)
            } else if keys[index] as usize == index {
                sgr(entries[index], true)
            } else {
                Vec::new()
            }
        });
        Self {
            keys,
            foreground,
            papers,
            background: sgr(background, true),
        }
    }

    pub fn key(&self, id: u8) -> u8 {
        self.keys[id as usize]
    }

    pub fn paper(&self, key: u8) -> &[u8] {
        &self.papers[key as usize]
    }

    pub fn foreground(&self, key: u8) -> &[u8] {
        &self.foreground[key as usize]
    }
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

    #[test]
    fn fallback_sequences_use_basic_ansi_codes() {
        let basic = Colors::new(Palette::Acid, ColorMode::Basic, None, None);
        assert_eq!(basic.background, b"\x1b[40m");
        assert_eq!(basic.foreground(basic.key(shade(0, 1.0))), b"\x1b[93m");
        assert_eq!(basic.key(shade(0, 0.0)), basic.key(shade(3, 0.1)));
        let plain = Colors::new(Palette::Acid, ColorMode::Plain, None, None);
        assert!(plain.background.is_empty());
        assert!(plain.foreground(plain.key(shade(0, 1.0))).is_empty());
    }
}
