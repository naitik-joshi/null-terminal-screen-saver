use crate::{
    audio::Signal,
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
    appeared: Option<f32>,
    last_time: f32,
    last_beat: f32,
    strike: f32,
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
        let available = (w * 82 / 100).min(w - 6).max(0);
        let aspect = 1.96;
        let width_per_row = aspect * source_width as f32 / MASK_HEIGHT as f32;
        let rows = ((h as f32 * 0.59)
            .min(36.0)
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

    pub fn draw(&mut self, f: &mut Frame, mode: Mode, config: &Config, time: f32, audio: Signal) {
        let id = &config.identity;
        if mode != Mode::Identity || !id.visible {
            self.appeared = None;
            self.strike = 0.0;
            self.last_beat = 0.0;
        }
        if !id.visible {
            return;
        }
        let animated = mode == Mode::Identity;
        if animated {
            self.prepare(&id.text, f.w, f.h);
            self.appeared.get_or_insert(time);
            let dt = (time - self.last_time).clamp(0.0, 0.2);
            self.strike = (self.strike - dt * 2.35).max(0.0);
            self.last_time = time;
            if audio.beat > 0.14 && audio.beat > self.last_beat + 0.033 {
                self.strike = self.strike.max((audio.beat * 1.8 + 0.36).min(1.0));
            }
            self.last_beat = audio.beat;
        }
        let large = animated && self.width > 0;
        let title_h = if large { self.height } else { 1 };
        let margin = i32::from(f.w >= 12) * 2;
        let available = f.w - margin * 2;
        let show_meta = f.h >= 6;
        let lines = [
            (id.subtitle.as_str(), shade(0, 0.68)),
            (id.secondary.as_str(), shade(1, 0.62)),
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
            (Layout::Auto, Mode::Orbit | Mode::Galaxy | Mode::Singularity) => Layout::BottomLeft,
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
        if !animated
            && id.layout == Layout::Auto
            && matches!(
                mode,
                Mode::Rain | Mode::Orbit | Mode::Galaxy | Mode::Singularity
            )
        {
            f.erase(x - 1, y - 1, width + 3, height + 2);
            if x > 0 && f.h >= 8 {
                let line = if config.ascii { '|' } else { '│' };
                for row in y..y + height {
                    f.put(x - 1, row, line, shade(1, 0.54));
                }
            }
        }
        if large {
            self.compose(
                f,
                config,
                title_x,
                y,
                time - self.appeared.unwrap_or(time),
                audio,
            );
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
            let gap = (f.h / 11).clamp(2, 5);
            let row = if y + height + gap + 1 < f.h {
                y + height + gap
            } else {
                (y - gap).max(0)
            };
            let width = (title_width + f.w / 8).max(f.w / 2).min(f.w - 6);
            let x = (f.w - width) / 2;
            let phase = 0.5 - 0.5 * (time * (0.98 + audio.bass * 0.14)).cos();
            let pulse = phase * (width - 1) as f32;
            let line = if config.ascii { '-' } else { '─' };
            for col in 0..width {
                let distance = (col as f32 - pulse).abs();
                let energy = (1.0 - distance / (7.0 + self.strike * 13.0)).max(0.0);
                f.put(
                    x + col,
                    row,
                    if col == 0 || col == width - 1 {
                        '+'
                    } else {
                        line
                    },
                    shade(if energy > 0.28 { 1 } else { 3 }, 0.14 + energy * 0.68),
                );
                if self.strike > 0.11 && distance < 9.0 && col % 4 == 0 {
                    f.put(x + col, row - 1, '.', shade(2, energy * self.strike * 0.68));
                }
            }
        }
    }
    fn compose(&self, f: &mut Frame, config: &Config, x: i32, y: i32, age: f32, audio: Signal) {
        let age = age.max(0.0);
        let phase = age % 16.0;
        let ease = |p: f32| {
            let p = p.clamp(0.0, 1.0);
            p * p * (3.0 - 2.0 * p)
        };
        let curtain = ease(phase / 2.25);
        let rebuild = ease((phase - 12.8) / 0.75) * (1.0 - ease((phase - 13.60) / 1.18));
        let release = ease((phase - 15.05) / 0.95);
        let impact = (rebuild * 0.60).max(self.strike);
        let sweep = ((age * 0.57).fract() * 1.34) - 0.17;
        let bass = audio.bass.sqrt().clamp(0.0, 1.0);
        let stretch = 1.0 + bass * 0.115;
        // Map shared edges, not point centers. Adjacent source cells then cover a
        // continuous interval even when bass expands a row by several columns.
        let width = (self.width as f32 * stretch).round() as i32;
        let origin = (x - (width - self.width) / 2).clamp(2, f.w - 2 - width);
        let edge = |col: i32| origin + (col as f32 * stretch).round() as i32;
        let clipped = |f: &mut Frame, px, py, ch, ink| {
            if px >= 2 && px < f.w - 2 && py >= 0 && py < f.h {
                f.put(px, py, ch, ink);
            }
        };
        let seam = if self.strike > 0.18 {
            1.07 - self.strike * 0.86
        } else {
            0.16 + rebuild * 0.64
        };

        // An offset silhouette reads as chromatic separation while leaving the front face intact.
        if impact > 0.14 {
            for point in self.points.iter().filter(|point| point.coverage < 16) {
                let row = point.y as f32 / self.height as f32;
                if (row - seam).abs() < 0.22 {
                    let dx = (impact * 7.0).ceil() as i32;
                    let px = edge(point.x);
                    let line = if config.ascii { ':' } else { '·' };
                    clipped(
                        f,
                        px - dx,
                        y + point.y - 1,
                        line,
                        shade(2, 0.39 + impact * 0.42),
                    );
                    clipped(
                        f,
                        px + dx,
                        y + point.y + 1,
                        line,
                        shade(1, 0.40 + impact * 0.39),
                    );
                }
            }
        }
        let mut row = -1;
        let mut normalized = 0.0;
        let mut slip = 0;
        for point in &self.points {
            if point.y != row {
                row = point.y;
                normalized = point.y as f32 / self.height as f32;
                let offset = (1.0 - (normalized - seam).abs() * 6.4).max(0.0);
                slip = (impact * offset * 7.2).round() as i32
                    * if (point.y / 2) & 1 == 0 { 1 } else { -1 };
                slip = slip.clamp(2 - origin, f.w - 2 - origin - width);
            }
            let column = point.x as f32 / self.width as f32;
            let reveal_at = column.mul_add(0.74, normalized * 0.18);
            let mask = ease((curtain - reveal_at + 0.09) * 10.0)
                * (1.0 - ease((release - (1.0 - reveal_at)) * 8.0));
            let scan = (1.0 - (column - sweep + normalized * 0.11).abs() * 8.5).max(0.0);
            let px = edge(point.x);
            let py = y + row;
            if mask < 0.87 {
                if point.grain & 7 == 0 {
                    let scatter = ((1.0 - mask) * 9.0).round() as i32;
                    let direction = if point.grain & 8 == 0 { -1 } else { 1 };
                    let side = (point.grain % 7) as i32 - 3;
                    clipped(
                        f,
                        px - scatter * 2,
                        py + scatter * direction + side,
                        '.',
                        shade(if direction == 1 { 1 } else { 3 }, 0.29 + mask * 0.37),
                    );
                }
                if mask < 0.12 {
                    continue;
                }
            }
            let light = f32::from(point.coverage) / 18.0;
            let ridge = (1.0 - (normalized - 0.29 - column * 0.12).abs() * 4.6).max(0.0);
            let layer = if scan > 0.62 && audio.treble > 0.16 {
                2
            } else if normalized > 0.73 {
                1
            } else if normalized > 0.42 {
                0
            } else {
                4
            };
            let glyph = if mask < 0.67 {
                b"*+:01"[point.grain as usize % 5] as char
            } else if config.ascii {
                b".:+#@#"[(light * 5.0) as usize] as char
            } else if light > 0.93 && (point.x + row * 2) % 7 < 4 {
                '█'
            } else if light > 0.71 {
                if point.grain & 3 == 0 { '▓' } else { '▒' }
            } else if light > 0.44 {
                '░'
            } else {
                '·'
            };
            let wave = (scan * audio.mids.sqrt() * 0.38 + ridge * 0.27 + bass * 0.17).min(0.61);
            let ink = shade(layer, (0.13 + light * 0.66 + wave + impact * 0.10) * mask);
            for dest in px..edge(point.x + 1) {
                f.put(dest + slip, py, glyph, ink);
            }
        }
    }
}

fn count(text: &str, width: i32) -> i32 {
    (text.chars().count() as i32).min(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_strokes_cover_their_full_span_and_respect_margins() {
        for (w, h) in [(80, 24), (150, 40), (211, 49)] {
            let mut text = Typography::default();
            text.prepare("NULL", w, h);
            for bass in [0.0, 0.09, 0.46, 1.0] {
                let stretch = 1.0 + f32::sqrt(bass) * 0.115;
                let expanded = (text.width as f32 * stretch).round() as i32;
                for x in [2, (w - text.width) / 2, w - 2 - text.width] {
                    let origin = (x - (expanded - text.width) / 2).clamp(2, w - 2 - expanded);
                    let mut frame = Frame::new(w as u16, h as u16);
                    text.compose(
                        &mut frame,
                        &Config::default(),
                        x,
                        2,
                        6.0,
                        Signal {
                            bass,
                            ..Signal::default()
                        },
                    );
                    for point in &text.points {
                        let start = (point.x as f32 * stretch).round() as i32;
                        let end = ((point.x + 1) as f32 * stretch).round() as i32;
                        for col in start..end {
                            assert!(frame.marked(origin + col, 2 + point.y));
                        }
                    }
                    for age in [0.6, 6.0, 13.6, 15.8] {
                        frame.clear();
                        text.compose(
                            &mut frame,
                            &Config::default(),
                            x,
                            2,
                            age,
                            Signal {
                                bass,
                                ..Signal::default()
                            },
                        );
                        for row in 0..h {
                            assert!(
                                [0, 1, w - 2, w - 1]
                                    .iter()
                                    .all(|&col| !frame.marked(col, row))
                            );
                        }
                    }
                }
            }
        }
    }
}
