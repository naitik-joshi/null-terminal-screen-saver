use crate::config::{Mode, Palette};

use super::Rgb;

// Official Catppuccin 1.8.0 colors, used under the MIT license.
struct Swatches {
    crust: u32,
    base: u32,
    text: u32,
    mauve: u32,
    lavender: u32,
    pink: u32,
    blue: u32,
    teal: u32,
    green: u32,
    peach: u32,
    rosewater: u32,
    red: u32,
    yellow: u32,
    mantle: u32,
    sapphire: u32,
}

const MOCHA: Swatches = Swatches {
    crust: 0x11111b,
    base: 0x1e1e2e,
    text: 0xcdd6f4,
    mauve: 0xcba6f7,
    lavender: 0xb4befe,
    pink: 0xf5c2e7,
    blue: 0x89b4fa,
    teal: 0x94e2d5,
    green: 0xa6e3a1,
    peach: 0xfab387,
    rosewater: 0xf5e0dc,
    red: 0xf38ba8,
    yellow: 0xf9e2af,
    mantle: 0x181825,
    sapphire: 0x74c7ec,
};

const MACCHIATO: Swatches = Swatches {
    crust: 0x181926,
    base: 0x24273a,
    text: 0xcad3f5,
    mauve: 0xc6a0f6,
    lavender: 0xb7bdf8,
    pink: 0xf5bde6,
    blue: 0x8aadf4,
    teal: 0x8bd5ca,
    green: 0xa6da95,
    peach: 0xf5a97f,
    rosewater: 0xf4dbd6,
    red: 0xed8796,
    yellow: 0xeed49f,
    mantle: 0x1e2030,
    sapphire: 0x7dc4e4,
};

const FRAPPE: Swatches = Swatches {
    crust: 0x232634,
    base: 0x303446,
    text: 0xc6d0f5,
    mauve: 0xca9ee6,
    lavender: 0xbabbf1,
    pink: 0xf4b8e4,
    blue: 0x8caaee,
    teal: 0x81c8be,
    green: 0xa6d189,
    peach: 0xef9f76,
    rosewater: 0xf2d5cf,
    red: 0xe78284,
    yellow: 0xe5c890,
    mantle: 0x292c3c,
    sapphire: 0x85c1dc,
};

const LATTE: Swatches = Swatches {
    crust: 0xdce0e8,
    base: 0xeff1f5,
    text: 0x4c4f69,
    mauve: 0x8839ef,
    lavender: 0x7287fd,
    pink: 0xea76cb,
    blue: 0x1e66f5,
    teal: 0x179299,
    green: 0x40a02b,
    peach: 0xfe640b,
    rosewater: 0xdc8a78,
    red: 0xd20f39,
    yellow: 0xdf8e1d,
    mantle: 0xe6e9ef,
    sapphire: 0x209fb5,
};

pub(super) fn colors(palette: Palette, scene: Option<Mode>) -> (Rgb, [Rgb; 5]) {
    let p = match palette {
        Palette::Mocha | Palette::MochaDark => &MOCHA,
        Palette::Macchiato => &MACCHIATO,
        Palette::Frappe => &FRAPPE,
        Palette::Latte => &LATTE,
        _ => unreachable!("Catppuccin flavor required"),
    };
    let light = palette == Palette::Latte;
    let values = match scene {
        Some(Mode::Rain) => [p.green, p.teal, p.sapphire, p.mantle, p.lavender],
        Some(Mode::Inferno) => [p.peach, p.pink, p.red, p.yellow, p.rosewater],
        Some(Mode::Dimension) => [p.lavender, p.blue, p.mauve, p.sapphire, p.text],
        Some(Mode::Orbit) => [p.peach, p.teal, p.pink, p.blue, p.rosewater],
        Some(Mode::Galaxy) => [p.mauve, p.blue, p.pink, p.lavender, p.text],
        Some(Mode::Singularity) => [p.peach, p.mauve, p.pink, p.blue, p.rosewater],
        Some(Mode::Spectrum) => [p.mauve, p.teal, p.peach, p.blue, p.text],
        _ => [p.mauve, p.lavender, p.pink, p.teal, p.text],
    };
    let tones = values.map(|tone| {
        let rgb = rgb(tone);
        if light {
            // Latte uses a pale canvas. Ground brighter accents in its Text color.
            let text = channels(p.text);
            let [r, g, b] = [rgb.0, rgb.1, rgb.2];
            let mix = |accent: u8, text: u8| ((u16::from(accent) * 3 + u16::from(text)) / 4) as u8;
            let [r, g, b] = [mix(r, text[0]), mix(g, text[1]), mix(b, text[2])];
            (r, g, b)
        } else {
            rgb
        }
    });
    let background = if light {
        p.base
    } else if palette == Palette::MochaDark {
        0x0b0b13
    } else {
        p.crust
    };
    (rgb(background), tones)
}

fn channels(hex: u32) -> [u8; 3] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

fn rgb(hex: u32) -> Rgb {
    let [r, g, b] = channels(hex);
    (r, g, b)
}
