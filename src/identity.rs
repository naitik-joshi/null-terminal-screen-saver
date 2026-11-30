use crate::{
    config::{Config, Layout, Mode},
    scene::hash,
    terminal::Frame,
    theme::shade,
};

const ATLAS: &[u8] = include_bytes!("identity_atlas.bin");
const GLYPHS: usize = 95;
const MASK_HEIGHT: usize = 55;
const TRACKING: usize = 3;

struct Glyph {
    width: usize,
    mask: &'static [u8],
}

impl Glyph {
    fn get(value: u8) -> Self {
        let index = usize::from(value - b' ');
        let width = usize::from(ATLAS[index]);
        let offset = GLYPHS
            + ATLAS[..index]
                .iter()
                .map(|&w| usize::from(w).div_ceil(4) * MASK_HEIGHT)
                .sum::<usize>();
        Self {
            width,
            mask: &ATLAS[offset..offset + width.div_ceil(4) * MASK_HEIGHT],
        }
    }

    fn at(&self, x: usize, y: usize) -> u8 {
        (self.mask[y * self.width.div_ceil(4) + x / 4] >> (x % 4 * 2)) & 3
    }
}

struct Point {
    x: i32,
    y: i32,
    coverage: u8,
    grain: u32,
}

#[derive(Default)]
pub struct Typography {
    text: String,
    points: Vec<Point>,
    size: (i32, i32),
    width: i32,
    height: i32,
}

impl Typography {
    fn prepare(&mut self, text: &str, w: i32, h: i32) {
        if self.text == text && self.size == (w, h) {
            return;
        }
        self.text.clear();
        self.text.push_str(text);
        self.size = (w, h);
        self.points.clear();
        self.width = 0;
        self.height = 0;

        if h < 15 || text.is_empty() || !text.bytes().all(|ch| (b' '..=b'~').contains(&ch)) {
            return;
        }
        let source_width = text
            .bytes()
            .map(|ch| usize::from(ATLAS[usize::from(ch - b' ')]) + TRACKING)
            .sum::<usize>()
            - TRACKING;
        let available = (w * 84 / 100).max(w - 30).min(w - 4).max(0);
        let aspect = 1.92;
        let width_per_row = aspect * source_width as f32 / MASK_HEIGHT as f32;
        let rows = ((h as f32 * 0.45)
            .min(30.0)
            .min(available as f32 / width_per_row)) as i32;
        if rows < 8 {
            return;
        }
        self.height = rows;
        self.width = (width_per_row * rows as f32).round() as i32;
        let scale = self.width as f32 / source_width as f32;
        let mut start = 0;
        for ch in text.bytes() {
            let glyph = Glyph::get(ch);
            let left = (start as f32 * scale).round() as i32;
            let right = ((start + glyph.width) as f32 * scale).round() as i32;
            let columns = (right - left).max(1);
            for y in 0..rows {
                for x in 0..columns {
                    let mut sum = 0;
                    for sy in [0.24, 0.74] {
                        let iy = (((y as f32 + sy) * MASK_HEIGHT as f32 / rows as f32) as usize)
                            .min(MASK_HEIGHT - 1);
                        for sx in [0.20, 0.53, 0.83] {
                            let ix = (((x as f32 + sx) * glyph.width as f32 / columns as f32)
                                as usize)
                                .min(glyph.width - 1);
                            sum += glyph.at(ix, iy);
                        }
                    }
                    if sum >= 4 {
                        self.points.push(Point {
                            x: left + x,
                            y,
                            coverage: sum,
                            grain: hash(((left + x) * 521 + y * 349) as u32),
                        });
                    }
                }
            }
            start += glyph.width + TRACKING;
        }
    }

    pub fn draw(
        &mut self,
        f: &mut Frame,
        mode: Mode,
        config: &Config,
        time: f32,
        energy: f32,
        clock: &str,
    ) {
        let id = &config.identity;
        if !id.visible {
            return;
        }
        let animated = mode == Mode::Identity;
        if animated {
            self.prepare(&id.text, f.w, f.h);
        }
        let large = animated && self.width > 0;
        let title_h = if large { self.height } else { 1 };
        let margin = i32::from(f.w >= 12) * 2;
        let available = f.w - margin * 2;
        let show_meta = f.h >= 6;
        let lines = [
            (id.subtitle.as_str(), shade(0, 0.68)),
            (id.secondary.as_str(), shade(1, 0.62)),
            (if id.date { clock } else { "" }, shade(4, 0.53)),
        ];
        let extra = lines
            .iter()
            .filter(|(line, _)| show_meta && !line.is_empty())
            .count() as i32;
        let gap = i32::from(large && extra > 0 && f.h >= 24);
        let height = if id.text.is_empty() { 0 } else { title_h } + extra + gap;
        let title_width = if large {
            self.width
        } else {
            count(&id.text, available)
        };
        let width = lines
            .iter()
            .filter(|_| show_meta)
            .map(|(line, _)| count(line, available))
            .fold(title_width, i32::max);
        if width == 0 {
            return;
        }
        let layout = match (id.layout, mode) {
            (Layout::Auto, Mode::Identity) => Layout::Center,
            (Layout::Auto, Mode::Rain) => Layout::BottomLeft,
            (Layout::Auto, Mode::Spectrum) => Layout::Top,
            (Layout::Auto, Mode::Dimension) => Layout::Bottom,
            (Layout::Auto, Mode::Inferno) => Layout::Top,
            (Layout::Auto, Mode::Hyperspace) => Layout::BottomLeft,
            (manual, _) => manual,
        };
        let left = matches!(layout, Layout::TopLeft | Layout::BottomLeft);
        let right = matches!(layout, Layout::TopRight | Layout::BottomRight);
        let x = if left {
            margin
        } else if right {
            f.w - margin - width
        } else {
            (f.w - width) / 2
        };
        let center = (f.h - height) / 2;
        let y = match layout {
            Layout::Top | Layout::TopLeft | Layout::TopRight => i32::from(f.h >= 5) * 2,
            Layout::Bottom | Layout::BottomLeft | Layout::BottomRight => {
                f.h - height - i32::from(f.h >= 8) * 2
            }
            _ if animated && id.layout == Layout::Auto => center - (f.h / 13).clamp(1, 4),
            _ => center,
        }
        .clamp(0, (f.h - height).max(0));
        let align = |w| {
            if left {
                x
            } else if right {
                x + width - w
            } else {
                x + (width - w) / 2
            }
        };
        let title_x = align(title_width);
        if !animated && id.layout == Layout::Auto && matches!(mode, Mode::Rain | Mode::Hyperspace) {
            f.erase(x - 1, y - 1, width + 3, height + 2);
            if x > 0 && f.h >= 8 {
                let line = if config.ascii { '|' } else { '│' };
                for row in y..y + height {
                    f.put(x - 1, row, line, shade(1, 0.54));
                }
            }
        }
        if large {
            f.erase(title_x - 1, y, title_width + 2, title_h);
            let beat = (time * 4.0) as u32;
            let cycle = time % 11.0;
            let glitch = (8.64..9.04).contains(&cycle) || energy > 0.72;
            let tear = (title_h as f32 * ((cycle - 8.64) * 2.4).clamp(0.0, 1.0)) as i32;
            for point in &self.points {
                if glitch && (point.y - tear).abs() <= 1 && point.grain % 5 < 3 {
                    let x = title_x + point.x;
                    let row = y + point.y;
                    f.put(x - 2, row, ':', shade(3, 0.81));
                    f.put(x + 2, row, '+', shade(2, 0.78));
                }
            }
            for point in &self.points {
                let edge = point.coverage < 12;
                let grain = if point.grain % 19 == beat % 19 {
                    hash(point.grain ^ beat)
                } else {
                    point.grain
                };
                let (symbols, lane, light): (&[u8], usize, f32) = if edge {
                    (
                        b":+*/" as &[u8],
                        if point.y * 3 > title_h * 2 { 0 } else { 1 },
                        0.34 + f32::from(point.coverage) * 0.049,
                    )
                } else if point.y * 5 >= title_h * 3 {
                    (b"B8M0H", 0, 0.76)
                } else if point.grain % 11 == 0 || point.y * 5 < title_h {
                    (b"B8M0H", 1, 0.84)
                } else {
                    (b"B8M0H", 4, 0.94)
                };
                f.put(
                    title_x + point.x,
                    y + point.y,
                    symbols[grain as usize % symbols.len()] as char,
                    shade(lane, light + energy * 0.14),
                );
            }
        } else {
            f.text(
                title_x,
                y,
                &id.text,
                title_width,
                shade(4, 0.96),
                config.ascii,
            );
        }
        let meta_y = y + if id.text.is_empty() { 0 } else { title_h } + gap;
        if show_meta {
            for (index, (text, ink)) in lines
                .iter()
                .filter(|(text, _)| !text.is_empty())
                .enumerate()
            {
                let width = count(text, available);
                f.text(
                    align(width),
                    meta_y + index as i32,
                    text,
                    width,
                    *ink,
                    config.ascii,
                );
            }
        }

        if animated && f.w >= 24 && f.h >= 13 {
            let inset = (f.h / 14).clamp(2, 5);
            let below = y + height + inset;
            let row = if below >= f.h - 1 {
                (y - inset).max(0)
            } else {
                below
            };
            let line_w = (f.w * 82 / 100).min(240);
            let x0 = (f.w - line_w) / 2;
            let phase = (time / 6.7).fract();
            let eased = phase * phase * (3.0 - 2.0 * phase);
            let pulse = (eased * (line_w - 1) as f32).round() as i32;
            let track = if config.ascii { '-' } else { '─' };
            let node = if config.ascii { 'o' } else { '◆' };
            let marker = if config.ascii { '+' } else { '┼' };
            let tail = (line_w / 10).clamp(5, 18);
            for i in 0..line_w {
                let distance = pulse - i;
                let (glyph, ink) = if distance == 0 {
                    (node, shade(0, 1.0))
                } else if (1..=tail).contains(&distance) {
                    (
                        track,
                        shade(
                            0,
                            0.85 - distance as f32 / tail as f32 * 0.52 + energy * 0.13,
                        ),
                    )
                } else if i == 0 || i == line_w - 1 || i == line_w / 2 {
                    (marker, shade(1, 0.47))
                } else {
                    (track, shade(3, 0.20))
                };
                f.put(x0 + i, row, glyph, ink);
            }
        }
    }
}

fn count(text: &str, width: i32) -> i32 {
    (text.chars().count() as i32).min(width)
}
