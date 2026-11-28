use crate::{
    config::{Config, Layout, Mode},
    scene::hash,
    terminal::Frame,
    theme::shade,
};

#[derive(Default)]
pub struct Typography {
    text: String,
    points: Vec<(i32, i32)>,
    columns: i32,
    rows: i32,
    width: i32,
    scale: (i32, i32),
}

impl Typography {
    fn prepare(&mut self, text: &str, w: i32, h: i32) {
        if self.text == text && self.columns == w && self.rows == h {
            return;
        }
        self.text.clear();
        self.text.push_str(text);
        self.columns = w;
        self.rows = h;
        self.points.clear();

        let natural = (text.chars().count() as i32 * 6 - 1).max(0);
        self.scale = if natural * 4 <= w - 10 && h >= 35 {
            (4, 2)
        } else if natural * 2 <= w - 4 {
            (2, 1)
        } else {
            (1, 1)
        };
        let supported = text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || " -_./!".contains(ch));
        if natural == 0 || h < 12 || natural * self.scale.0 > w - 2 || !supported {
            self.width = 0;
            return;
        }

        self.width = natural * self.scale.0;
        for (column, ch) in text.chars().enumerate() {
            for (row, mask) in bitmap(ch.to_ascii_uppercase()).into_iter().enumerate() {
                for bit in 0..5 {
                    if mask & (16 >> bit) == 0 {
                        continue;
                    }
                    for dy in 0..self.scale.1 {
                        for dx in 0..self.scale.0 {
                            self.points.push((
                                (column as i32 * 6 + bit) * self.scale.0 + dx,
                                row as i32 * self.scale.1 + dy,
                            ));
                        }
                    }
                }
            }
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
        let title_h = if large { 7 * self.scale.1 } else { 1 };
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
        let gap = i32::from(large && extra > 0);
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
            (Layout::Auto, Mode::Rain) => Layout::TopLeft,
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
            _ if animated && id.layout == Layout::Auto => center - i32::from(f.h >= 16) * 2,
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
        if large {
            f.erase(title_x - 1, y, title_width + 2, title_h);
            let tick = (time * 9.0) as u32;
            let glitch = (time % 5.8 > 5.55) || energy > 0.62;
            let scan = (time * 3.0) as i32 % (title_h + 5);
            let ink = shade(4, 0.82 + energy * 0.16);
            let alt = shade(1, 0.77 + energy * 0.18);
            let pink = shade(2, 0.55 + energy * 0.4);
            let blue = shade(3, 0.61 + energy * 0.32);
            let glyphs = b"0088BB##%%M&W";
            if glitch {
                for &(dx, dy) in &self.points {
                    if hash((tick / 2) ^ (dy as u32 * 19 + dx as u32 / 7)) % 9 < 2 {
                        f.put(title_x + dx + 1, y + dy, ':', pink);
                        f.put(title_x + dx - 1, y + dy, '.', blue);
                    }
                }
            }
            for &(dx, dy) in &self.points {
                let seed = hash((dy * 541 + dx) as u32);
                let changing = seed % 8 == tick % 8;
                let index =
                    (if changing { hash(seed ^ tick) } else { seed }) as usize % glyphs.len();
                let lane = if dy == scan || (dy + dx / 8) % 9 == 8 {
                    alt
                } else {
                    ink
                };
                f.put(title_x + dx, y + dy, glyphs[index] as char, lane);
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
            let above = y + height + 2 >= f.h - 1;
            let row = if above { y - 2 } else { y + height + 2 };
            let line_w = (f.w * 3 / 5).min(92);
            let x0 = (f.w - line_w) / 2;
            let phase = (time * (0.18 + energy * 0.04)).fract();
            let pulse = (phase * (line_w - 1) as f32) as i32;
            let dim = shade(1, 0.16);
            let lit = shade(0, 0.5 + energy * 0.30);
            for i in 0..line_w {
                let ink = if (0..=8).contains(&(pulse - i)) {
                    lit
                } else {
                    dim
                };
                let glyph = if i == pulse {
                    'o'
                } else if i % 8 == 0 {
                    '+'
                } else {
                    '-'
                };
                f.put(x0 + i, row, glyph, ink);
            }
            f.put(x0 - 1, row, '[', lit);
            f.put(x0 + line_w, row, ']', lit);
        }
    }
}

fn count(text: &str, width: i32) -> i32 {
    (text.chars().count() as i32).min(width)
}

// Original 5-by-7 uppercase grid. Each five-bit value encodes one row.
fn bitmap(ch: char) -> [u8; 7] {
    match ch {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '.' => [0, 0, 0, 0, 0, 6, 6],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        _ => [0; 7],
    }
}
